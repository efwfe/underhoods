//! 公共流程：写草稿 → 程序校验 → 独立复核 → 入库。有问题就退回修改，每一步都存盘。
use crate::{
    agent,
    home::{write_atomic, Home},
    review::{self, Claim, Finding, Verdict},
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Condvar, Mutex},
    thread,
};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Write,
    Check,
    Review,
}

/// 断点。重跑时从这里继续。
#[derive(Serialize, Deserialize)]
pub struct State {
    /// 输入的标识；变了就不能沿用断点
    key: Value,
    pub review: bool,
    step: Step,
    /// 附在提示词后面的修改要求
    note: String,
    /// 本轮已因程序校验退回过
    repaired: bool,
    /// 已因复核退回过
    revised: bool,
    /// 已通过复核的结论内容
    passed: Vec<String>,
    /// 修改后仍被降级的结论，入库时标明
    pub weak: Vec<(String, Finding)>,
}

impl State {
    /// `claims` 里通过的数量，以及被降级的判定。
    pub fn tally<'a>(&self, claims: impl Iterator<Item = &'a Claim>) -> (usize, Vec<Finding>) {
        let (mut passed, mut down) = (0, vec![]);
        for c in claims {
            match self.weak.iter().find(|(k, _)| *k == c.key()) {
                Some((_, f)) => down.push(Finding {
                    claim: c.id.clone(),
                    ..f.clone()
                }),
                None => passed += 1,
            }
        }
        (passed, down)
    }
}

pub struct Checked<D> {
    pub draft: D,
    pub claims: Vec<Claim>,
    pub errs: Vec<String>,
}

/// 一项任务。草稿目录是 `work/analysis`，复核目录是 `work/review`。
pub trait Job {
    type Draft;
    fn label(&self) -> &str;
    fn work(&self) -> PathBuf;
    /// 除工作目录外，允许 agent 读取的目录
    fn source(&self) -> PathBuf;
    fn key(&self) -> Value;
    fn first(&self) -> Step {
        Step::Write
    }
    /// 开始时显示的说明
    fn intro(&self) -> String;
    fn prompt(&self) -> &str;
    fn review_prompt(&self) -> String;
    /// 退回修改时，说明该回到哪里核对
    fn recheck(&self) -> &str;
    fn prepare(&self) -> Result<()>;
    fn before_write(&self) -> Result<()> {
        Ok(())
    }
    fn before_review(&self) -> Result<()> {
        Ok(())
    }
    fn check(&self) -> Result<Checked<Self::Draft>>;
    /// 调用时持有知识库锁。
    fn import(&self, checked: &Checked<Self::Draft>, st: &State) -> Result<Vec<String>>;
}

/// 让复核者判定 `todo`；格式不对时重试一次。
fn ask_reviewer(home: &Home, job: &impl Job, todo: &[&Claim]) -> Result<Vec<Finding>> {
    job.before_review()?;
    let dir = job.work().join("review");
    review::write_claims(&dir.join("input/claims.json"), todo)?;
    let out = dir.join("out/verdicts.json");
    fs::create_dir_all(dir.join("out"))?;
    let text = job.review_prompt();
    let mut ask = text.clone();
    for last in [false, true] {
        if out.exists() && !last {
            fs::remove_file(&out)?;
        }
        agent::call(home, job.label(), "review", &dir, &job.source(), &ask)?;
        match review::read(&out, todo) {
            Ok(v) => return Ok(v),
            Err(m) if last => {
                bail!("复核结果不完整，知识库没有改动。重跑同一命令会重新复核\n- {m}")
            }
            Err(m) => {
                ask = format!("{text}\nout/verdicts.json 有以下问题，请补全或修正：\n- {m}\n")
            }
        }
    }
    unreachable!()
}

/// 执行一项任务直到入库，返回写入的记录。
pub fn drive<J: Job>(home: &Home, job: &J, review: bool, fresh: bool) -> Result<Vec<String>> {
    let work = job.work();
    let say = |m: String| eprintln!("[{}] {m}", job.label());
    let file = work.join("state.json");
    let saved = fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<State>(&t).ok())
        .filter(|s| !fresh && s.key == job.key());
    let mut resumed = saved.is_some();
    let mut st = match saved {
        Some(s) => {
            say("从上次的断点继续（从头开始请加 --fresh）".into());
            s
        }
        None => {
            if work.exists() {
                fs::remove_dir_all(&work)?;
            }
            job.prepare()?;
            State {
                key: job.key(),
                review,
                step: job.first(),
                note: String::new(),
                repaired: false,
                revised: false,
                passed: vec![],
                weak: vec![],
            }
        }
    };
    st.review = review;
    if !review && st.step == Step::Review {
        st.step = Step::Check;
    }
    let save = |st: &State| write_atomic(&file, &serde_json::to_string_pretty(st)?);
    save(&st)?;

    let desk = work.join("analysis");
    let draft = desk.join("out");
    fn todo<'a>(st: &State, all: &'a [Claim]) -> Vec<&'a Claim> {
        all.iter()
            .filter(|c| {
                let k = c.key();
                !st.passed.contains(&k) && !st.weak.iter().any(|(w, _)| *w == k)
            })
            .collect()
    }
    loop {
        match st.step {
            Step::Write => {
                say(if st.note.is_empty() {
                    job.intro()
                } else {
                    "修改中".into()
                });
                let mut ask = format!("{}{}", job.prompt(), st.note);
                if resumed {
                    ask += "\nout/ 里可能有上次中断时留下的草稿，先检查再继续，不必从头重写。\n";
                }
                job.before_write()?;
                agent::call(home, job.label(), "write", &desk, &job.source(), &ask)?;
                st.step = Step::Check;
            }
            Step::Check => {
                // 校验和写入必须在同一把锁里：别的任务可能刚改过共享的记录。
                let lock = home.lock()?;
                let c = job.check()?;
                if c.errs.is_empty() {
                    if !st.review || todo(&st, &c.claims).is_empty() {
                        let ids = job.import(&c, &st)?;
                        fs::remove_dir_all(&work)?;
                        return Ok(ids);
                    }
                    st.step = Step::Review;
                } else {
                    drop(lock);
                    let list = c.errs.join("\n- ");
                    st.note = format!("\n你已在 out/ 写过一版，工具校验发现以下问题。{}后修正，不要为了通过校验而编造内容：\n- {list}\n", job.recheck());
                    st.step = Step::Write;
                    let stop = st.repaired;
                    st.repaired = !stop;
                    save(&st)?;
                    if stop {
                        bail!("校验未通过，知识库没有改动。草稿保留在 {}，重跑同一命令会继续修改\n- {list}", draft.display());
                    }
                    say(format!("校验发现 {} 处问题，退回修改", c.errs.len()));
                }
            }
            Step::Review => {
                let c = job.check()?;
                let todo = todo(&st, &c.claims);
                say(format!("独立复核 {} 条结论", todo.len()));
                let found = ask_reviewer(home, job, &todo)?;
                let mut bad = vec![];
                for c in &todo {
                    let f = found.iter().find(|f| f.claim == c.id).context("缺少判定")?;
                    if f.verdict == Verdict::Pass {
                        st.passed.push(c.key());
                    } else {
                        bad.push((c.key(), f.clone()));
                    }
                }
                let refuted = bad
                    .iter()
                    .filter(|b| b.1.verdict == Verdict::Refute)
                    .count();
                let list: Vec<String> = bad
                    .iter()
                    .map(|(_, f)| {
                        let v = if f.verdict == Verdict::Refute {
                            "推翻"
                        } else {
                            "降级"
                        };
                        format!("{}（{v}）：{} 建议：{}", f.claim, f.reason, f.suggestion)
                    })
                    .collect();
                let list = list.join("\n- ");
                st.step = Step::Check;
                if refuted > 0 || (!bad.is_empty() && !st.revised) {
                    st.note = format!("\n你已在 out/ 写过一版，独立复核者对以下结论提出异议。{}：异议成立就改正或删去该结论，并同步修改正文；不成立就保留结论，补上更有力的依据。没有异议的部分不要改动：\n- {list}\n", job.recheck());
                    st.step = Step::Write;
                    st.repaired = false;
                    let stop = st.revised;
                    st.revised = true;
                    save(&st)?;
                    if stop {
                        bail!("修改后仍有 {refuted} 条结论被复核推翻，知识库没有改动。草稿保留在 {}，重跑同一命令会继续修改\n- {list}", draft.display());
                    }
                    say(format!(
                        "复核推翻 {refuted} 条、降级 {} 条，退回修改",
                        bad.len() - refuted
                    ));
                } else {
                    st.weak.extend(bad);
                }
            }
        }
        resumed = false;
        save(&st)?;
    }
}

/// 覆盖或删除记录前先备份。`rel` 是 `knowledge/` 下的路径。
pub fn backup(home: &Home, stamp: &str, rel: &str) -> Result<()> {
    let from = home.knowledge().join(rel);
    if from.exists() {
        let to = home.root.join("backup").join(stamp).join(rel);
        fs::create_dir_all(to.parent().context("备份路径无效")?)?;
        fs::copy(&from, to)?;
    }
    Ok(())
}

pub fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S%3f").to_string()
}

/// 草稿目录里只允许普通文件，防止借符号链接读到别处。
pub fn only_files(out: &Path) -> Result<()> {
    for kind in crate::home::KINDS {
        let dir = out.join(format!("{kind}s"));
        if !dir.is_dir() {
            continue;
        }
        for f in fs::read_dir(dir)? {
            let f = f?;
            if !f.file_type()?.is_file() {
                bail!("草稿里有非普通文件：{}", f.path().display());
            }
        }
    }
    Ok(())
}

struct Queue {
    waiting: Vec<String>,
    /// 正在运行的任务独占的东西
    held: Vec<String>,
}

/// 同时运行多项任务，返回失败的数量。一个失败不影响其他。
///
/// `needs` 返回一项任务要独占的东西；有冲突的任务会等前一个完成。
pub fn pool(
    ids: &[String],
    jobs: usize,
    needs: impl Fn(&str) -> Vec<String> + Sync,
    run: impl Fn(&str) -> Result<Vec<String>> + Sync,
) -> usize {
    let queue = Mutex::new(Queue {
        waiting: ids.to_vec(),
        held: vec![],
    });
    let changed = Condvar::new();
    let failed = Mutex::new(0);
    let next = || -> Option<(String, Vec<String>)> {
        let mut q = queue.lock().unwrap();
        let mut told = false;
        loop {
            if q.waiting.is_empty() {
                return None;
            }
            for i in 0..q.waiting.len() {
                let need = needs(&q.waiting[i]);
                if !need.iter().any(|p| q.held.contains(p)) {
                    q.held.extend(need.iter().cloned());
                    return Some((q.waiting.remove(i), need));
                }
            }
            if !told {
                eprintln!(
                    "{} 等待中：先由一个项目定义新问题 {}",
                    q.waiting.join("、"),
                    q.held.join("、")
                );
                told = true;
            }
            q = changed.wait(q).unwrap();
        }
    };
    thread::scope(|s| {
        for _ in 0..jobs.min(ids.len()) {
            s.spawn(|| {
                while let Some((id, need)) = next() {
                    let start = std::time::Instant::now();
                    let result = run(&id);
                    let secs = start.elapsed().as_secs();
                    match result {
                        Ok(r) => println!(
                            "[{id}] 完成，用时 {} 分 {} 秒，写入 {} 条记录：\n  {}",
                            secs / 60,
                            secs % 60,
                            r.len(),
                            r.join("\n  ")
                        ),
                        Err(e) => {
                            eprintln!("[{id}] 失败：{e:#}");
                            *failed.lock().unwrap() += 1;
                        }
                    }
                    queue.lock().unwrap().held.retain(|p| !need.contains(p));
                    changed.notify_all();
                }
            });
        }
    });
    failed.into_inner().unwrap()
}
