//! unders：收集、分类并分析 GitHub 项目的设计。
mod agent;
mod analyze;
mod check;
mod domain;
mod github;
mod home;
mod lineage;
mod mcp;
mod pipeline;
mod review;
mod search;
mod setup;
mod skill;
mod stats;
mod synth;

use analyze::{Mode, Options};
use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use home::{today, Entry, Home};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "uh",
    version,
    about = "underhoods (uh): collect, classify, and analyze open-source GitHub project designs. Data dir: ~/.underhoods (override with UNDERHOODS_HOME)"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Project,
    Problem,
    Decision,
    Pattern,
}

#[derive(Subcommand)]
enum Cmd {
    /// 收集一个或多个 GitHub 项目，并自动归入领域
    Add {
        /// owner/repo 或 GitHub 地址，可以写多个
        #[arg(required = true)]
        repos: Vec<String>,
        /// 收集后立即分析设计
        #[arg(long)]
        analyze: bool,
        /// 分析后对受影响的问题做一次综合
        #[arg(long, requires = "analyze")]
        synthesize: bool,
        /// 手动指定领域，用逗号分隔
        #[arg(long, value_delimiter = ',')]
        domain: Vec<String>,
        /// 同时分析的项目数
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
    },
    /// 用 agent 同时分析一个或多个项目的设计，校验后写入知识库
    Analyze {
        #[arg(required_unless_present = "pending")]
        projects: Vec<String>,
        /// 分析所有还没分析或已过期的项目
        #[arg(long, conflicts_with = "projects")]
        pending: bool,
        /// 与 --pending 一起用，只分析某个领域
        #[arg(long, requires = "pending")]
        domain: Option<String>,
        /// 同时分析的项目数
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
        /// 要回答的问题 id，可重复；默认按领域自动选择
        #[arg(long = "problem")]
        problems: Vec<String>,
        /// 完成后对受影响的问题做一次综合
        #[arg(long)]
        synthesize: bool,
        /// 不做独立复核，省去一部分额度；记录会标为未复核
        #[arg(long)]
        no_review: bool,
        /// 忽略上次的断点，从头开始
        #[arg(long)]
        fresh: bool,
        /// 只显示提示词，不运行
        #[arg(long)]
        dry_run: bool,
    },
    /// 对已有的分析做独立复核，有问题的退回修改
    Review {
        #[arg(required_unless_present = "pending")]
        projects: Vec<String>,
        /// 复核所有还有未复核决策的项目
        #[arg(long, conflicts_with = "projects")]
        pending: bool,
        /// 同时复核的项目数
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
        /// 忽略上次的断点，从头开始
        #[arg(long)]
        fresh: bool,
    },
    /// 对照一个问题的全部决策，合并重复的模式，更新解释
    Synthesize {
        /// 问题 id，可以写多个
        #[arg(required_unless_present = "pending")]
        problems: Vec<String>,
        /// 综合所有在上次之后有新决策的问题
        #[arg(long, conflicts_with = "problems")]
        pending: bool,
        /// 同时综合的问题数
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
        /// 不做独立复核
        #[arg(long)]
        no_review: bool,
        /// 忽略上次的断点，从头开始
        #[arg(long)]
        fresh: bool,
    },
    /// 标明两个项目同源，统计共识时只算一个样本
    Lineage {
        project: String,
        /// 谱系名，通常是同源项目的 id；填项目自己的 id 表示独立
        lineage: String,
    },
    /// 按项目汇总 agent 用量
    Usage {
        #[arg(long)]
        json: bool,
    },
    /// 列出已收集的项目
    List {
        #[arg(long)]
        domain: Option<String>,
        /// 按 GitHub 标签筛选
        #[arg(long)]
        label: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// 显示一个项目或一条知识记录
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// 按关键词检索，多个词用空格隔开
    Search {
        query: String,
        #[arg(long)]
        kind: Option<Kind>,
        #[arg(long)]
        domain: Option<String>,
        #[arg(long, default_value_t = 10)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// 列出领域及其项目数
    Domains {
        #[arg(long)]
        json: bool,
    },
    /// 重新分类，或手动指定领域
    Classify {
        project: Option<String>,
        /// 手动指定领域，用逗号分隔，第一个为主领域
        #[arg(long, value_delimiter = ',')]
        set: Vec<String>,
        /// 取消手动指定，恢复自动分类
        #[arg(long, conflicts_with = "set")]
        auto: bool,
        /// 重新分类全部项目
        #[arg(long, conflicts_with_all = ["project", "set", "auto"])]
        all: bool,
    },
    /// 更新项目的元数据和代码；代码有变化时，已有分析会标为 stale
    Update { project: String },
    /// 移除项目及本地代码；已写好的知识记录会保留
    Remove { project: String },
    /// 校验全部知识记录
    Check {
        #[arg(long)]
        json: bool,
    },
    /// 重新计算共识、视图和索引
    Rebuild,
    /// 创建数据目录
    Init {
        /// 用当前版本覆盖协议、方法与模板；不影响你的数据
        #[arg(long)]
        refresh: bool,
    },
    /// 安装跨 Agent Skill（默认写入 ~/.agents/skills/unders 并自动同步到已探测的 agent）
    InstallSkill {
        /// 指定目标（可重复或逗号分隔）：agents、claude、codex、cursor、gemini、opencode、windsurf、pi、all
        #[arg(long, value_delimiter = ',')]
        target: Vec<String>,
        /// 安装到自定义 skills 目录（可重复），写入 <dir>/unders/SKILL.md
        #[arg(long)]
        dir: Vec<PathBuf>,
        /// 列出各 agent 的 skill 探测与安装状态
        #[arg(long)]
        list: bool,
        /// 卸载已安装的 skill
        #[arg(long, conflicts_with = "list")]
        uninstall: bool,
    },
    /// 启动只读 MCP Server（stdio），或生成/写入各 agent 的 MCP 配置
    Mcp {
        /// 打印标准 mcpServers JSON 配置片段
        #[arg(long)]
        print_config: bool,
        /// 为已探测到的 agent（或 --target 指定目标）合并写入 MCP 配置
        #[arg(long, conflicts_with = "print_config")]
        install: bool,
        /// 与 --install 配合使用：claude、cursor、gemini、windsurf、codex、pi、all
        #[arg(long, value_delimiter = ',', requires = "install")]
        target: Vec<String>,
    },
    /// 初始化数据目录并默认安装跨 Agent Skill（MCP 需通过 --mcp 显式启用）
    Setup {
        /// 同时为已探测到的 agent 写入只读 MCP 配置
        #[arg(long)]
        mcp: bool,
        /// 配置分析后端预设：auto、claude、codex、gemini、opencode、pi
        #[arg(long)]
        agent: Option<String>,
        /// 与 --agent 配合，覆盖已有不同 preset 的 config.yaml
        #[arg(long, requires = "agent")]
        force_agent: bool,
    },
    /// 诊断二进制、数据目录、Skill、MCP 及 agent 后端状态
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// 输出给 agent 使用的自发现说明
    Guide {
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    if let Err(e) = run(Cli::parse().cmd) {
        eprintln!("错误：{e:#}");
        std::process::exit(1);
    }
}

fn check_domains(home: &Home, ids: &[String]) -> Result<()> {
    let known = domain::load(home)?;
    if let Some(bad) = ids.iter().find(|d| !known.iter().any(|k| k.id == **d)) {
        let all: Vec<_> = known.iter().map(|k| k.id.as_str()).collect();
        bail!(
            "没有领域 {bad}。可用：{}。新领域请加到 {}",
            all.join("、"),
            home.root.join("domains.yaml").display()
        );
    }
    Ok(())
}

/// 从 GitHub 取元数据，更新到登记项。
fn refresh(e: &mut Entry, meta: &Value) {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    e.repo = format!("https://github.com/{}", text(&meta["full_name"]));
    e.description = text(&meta["description"]);
    e.language = text(&meta["language"]);
    e.license = text(&meta["license"]["spdx_id"]);
    e.stars = meta["stargazers_count"].as_u64().unwrap_or(0);
    e.archived = meta["archived"].as_bool().unwrap_or(false);
    e.topics = meta["topics"]
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .collect();
    e.source = meta["source"]["full_name"].as_str().map(Into::into);
    e.updated_on = today();
}

/// 项目已收集过：补上缺少的代码，并应用这次指定的领域。
fn already(home: &Home, e: &Entry, manual: &[String], note: &str) -> Result<Entry> {
    let dir = home.clone_dir(&e.id);
    if !dir.join(".git").exists() {
        let _project = home.lock_project(&e.id)?;
        eprintln!("补下载代码 {}", e.full_name());
        github::checkout(e.full_name(), &dir, Some(&e.commit))?;
    }
    println!("已收集过：{}{note}（用 unders update {} 更新）", e.id, e.id);
    if manual.is_empty() {
        return Ok(e.clone());
    }
    let _lock = home.lock()?;
    let mut e = home.find(&e.id)?;
    e.domains = manual.to_vec();
    e.manual_domains = true;
    home.save(&e)?;
    stats::rebuild(home)?;
    print_domains(&e, &[]);
    Ok(e)
}

fn same<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    entries
        .iter()
        .find(|e| e.full_name().eq_ignore_ascii_case(name))
}

fn add(home: &Home, repo: &str, manual: Vec<String>) -> Result<Entry> {
    check_domains(home, &manual)?;
    let asked = github::parse(repo)?;
    if let Some(e) = same(&home.entries()?, &asked) {
        return already(home, e, &manual, "");
    }
    let meta = github::metadata(&asked)?;
    // 改名或转移过的仓库会返回新名字；以它为准，并再查一次重复。
    let name = github::parse(
        meta["full_name"]
            .as_str()
            .context("GitHub 返回的内容缺少 full_name")?,
    )?;
    if let Some(e) = same(&home.entries()?, &name) {
        return already(home, e, &manual, &format!("，{asked} 已改名为 {name}"));
    }
    // 知识库锁只在定 id 和保存时短暂持有；下载可能很慢，不能挡住其他任务。
    let (id, commit, _project) = reserve(home, &asked, &name)?;
    let mut e = Entry {
        id,
        repo: format!("https://github.com/{name}"),
        description: String::new(),
        language: String::new(),
        license: String::new(),
        stars: 0,
        archived: false,
        topics: vec![],
        domains: manual.clone(),
        manual_domains: !manual.is_empty(),
        lineage: None,
        source: None,
        commit: String::new(),
        added_on: today(),
        updated_on: today(),
    };
    refresh(&mut e, &meta);
    eprintln!("下载代码 {name}");
    let dir = home.clone_dir(&e.id);
    e.commit = github::checkout(&name, &dir, commit.as_deref())?;
    let lock = home.lock()?;
    // 下载期间，另一个进程可能已经收集了同一个项目。
    if let Some(other) = same(&home.entries()?, &name) {
        if other.id != e.id {
            std::fs::remove_dir_all(&dir)?;
        }
        drop(lock);
        return already(home, other, &manual, "");
    }
    let hits = domain::apply(home, &mut e)?;
    home.save(&e)?;
    stats::rebuild(home)?;
    println!("已收集 {}（{}）", e.id, e.full_name());
    print_domains(&e, &hits);
    Ok(e)
}

/// 选定 id 并占住它，返回 id、应使用的 commit 和项目锁。
fn reserve(
    home: &Home,
    asked: &str,
    name: &str,
) -> Result<(String, Option<String>, std::fs::File)> {
    let _lock = home.lock()?;
    let entries = home.entries()?;
    let records = home.records()?;
    // 移除后重新收集时，沿用知识库里原来的 id 和 commit。
    let known = records.iter().find(|r| {
        let repo = r.str("repo").trim_start_matches("https://github.com/");
        r.kind == "project" && (repo.eq_ignore_ascii_case(name) || repo.eq_ignore_ascii_case(asked))
    });
    if let Some(r) = known {
        let lock = home.lock_project(r.id())?;
        return Ok((r.id().into(), Some(r.str("commit").into()), lock));
    }
    let (owner, short) = name.split_once('/').context("仓库名无效")?;
    for id in [
        github::slug(short),
        github::slug(&format!("{owner}-{short}")),
    ] {
        let taken = !home::valid_id(&id)
            || entries.iter().any(|e| e.id == id)
            || records.iter().any(|r| r.kind == "project" && r.id() == id);
        if taken {
            continue;
        }
        // 占不到锁，说明别的进程正用这个 id 收集项目。
        if let Ok(lock) = home.lock_project(&id) {
            return Ok((id, None, lock));
        }
    }
    bail!("无法为 {name} 生成不重复的 id")
}

fn print_domains(e: &Entry, hits: &[domain::Hit]) {
    println!(
        "领域：{}{}",
        e.domains.join("、"),
        if e.manual_domains {
            "（手动指定）"
        } else {
            ""
        }
    );
    for h in hits {
        println!("  {}：{}", h.id, h.reasons.join("、"));
    }
    if e.domains == [domain::NONE] {
        println!(
            "  没有匹配的规则。可以手动指定：unders classify {} --set <领域>",
            e.id
        );
    }
}

fn run_analysis(home: &Home, ids: &[String], opt: &Options, synthesize: bool) -> Result<()> {
    let failed = analyze::run_many(home, ids, opt);
    if ids.len() > 1 {
        println!(
            "共 {} 个项目，成功 {}，失败 {failed}",
            ids.len(),
            ids.len() - failed
        );
    }
    print_kin(home, ids)?;
    let records = home.records()?;
    let mut todo = synth::pending(&records);
    todo.retain(|p| {
        records.iter().any(|r| {
            r.kind == "decision"
                && r.str("problem") == p
                && ids.iter().any(|i| i == r.str("project"))
        })
    });
    if !todo.is_empty() {
        if synthesize {
            run_synthesis(home, &todo, opt.jobs, opt.review, opt.fresh)?;
        } else {
            println!(
                "这些问题有了新的决策，可以综合：unders synthesize {}",
                todo.join(" ")
            );
        }
    }
    if failed > 0 {
        bail!("{failed} 个项目没有完成");
    }
    Ok(())
}

fn run_synthesis(
    home: &Home,
    ids: &[String],
    jobs: usize,
    review: bool,
    fresh: bool,
) -> Result<()> {
    let failed = pipeline::pool(
        ids,
        jobs,
        |_| vec![],
        |id| synth::run(home, id, review, fresh),
    );
    if failed > 0 {
        bail!("{failed} 个问题没有完成综合");
    }
    Ok(())
}

/// 提示可能同源的项目；`ids` 为空时检查全部。
fn print_kin(home: &Home, ids: &[String]) -> Result<()> {
    let records = home.records()?;
    let analyzed = |id: &str| records.iter().any(|r| r.kind == "project" && r.id() == id);
    for (a, b, why) in lineage::hints(home, &home.entries()?, &records) {
        if analyzed(&a) && analyzed(&b) && (ids.is_empty() || ids.contains(&a) || ids.contains(&b))
        {
            println!("提醒：{a} 与 {b} 可能同源（{why}），目前按两个独立样本计算。若确认同源：unders lineage {a} {}", lineage::of(&b, &records));
        }
    }
    Ok(())
}

fn push_unique(ids: &mut Vec<String>, id: String) {
    if !ids.contains(&id) {
        ids.push(id);
    }
}

fn run(cmd: Cmd) -> Result<()> {
    let home = Home::open()?;
    if !home.root.join("index.json").exists() {
        let _lock = home.lock()?;
        stats::rebuild(&home)?;
    }
    match cmd {
        Cmd::Add {
            repos,
            analyze,
            synthesize,
            domain,
            jobs,
        } => {
            check_domains(&home, &domain)?;
            let (mut ids, mut failed) = (vec![], 0);
            for repo in &repos {
                match add(&home, repo, domain.clone()) {
                    Ok(e) => push_unique(&mut ids, e.id),
                    Err(e) => {
                        eprintln!("{repo} 收集失败：{e:#}");
                        failed += 1;
                    }
                }
            }
            if analyze && !ids.is_empty() {
                let opt = Options {
                    mode: Mode::Analyze,
                    problems: vec![],
                    review: true,
                    fresh: false,
                    jobs: jobs.into(),
                };
                run_analysis(&home, &ids, &opt, synthesize)?;
            } else {
                let records = home.records()?;
                let mut todo = vec![];
                for id in &ids {
                    if stats::status(&home.find(id)?, &records) == "collected" {
                        todo.push(id.as_str());
                    }
                }
                if !todo.is_empty() {
                    println!("下一步：unders analyze {}", todo.join(" "));
                }
            }
            if failed > 0 {
                bail!("{failed} 个项目收集失败");
            }
        }
        Cmd::Analyze {
            projects,
            pending,
            domain,
            jobs,
            problems,
            synthesize,
            no_review,
            fresh,
            dry_run,
        } => {
            let mut ids = vec![];
            if pending {
                if let Some(d) = &domain {
                    check_domains(&home, std::slice::from_ref(d))?;
                }
                let records = home.records()?;
                for e in home.entries()? {
                    if stats::status(&e, &records) != "analyzed"
                        && domain.as_ref().is_none_or(|d| e.domains.contains(d))
                    {
                        ids.push(e.id);
                    }
                }
                if ids.is_empty() {
                    println!("没有待分析的项目");
                    return Ok(());
                }
            }
            // 先确认全部存在，再开始花费额度。
            for p in &projects {
                push_unique(&mut ids, home.find(p)?.id);
            }
            if dry_run {
                for id in &ids {
                    println!("{}", analyze::preview(&home, id, &problems)?);
                }
            } else {
                let opt = Options {
                    mode: Mode::Analyze,
                    problems,
                    review: !no_review,
                    fresh,
                    jobs: jobs.into(),
                };
                run_analysis(&home, &ids, &opt, synthesize)?;
            }
        }
        Cmd::Review {
            projects,
            pending,
            jobs,
            fresh,
        } => {
            let records = home.records()?;
            let mut ids = vec![];
            if pending {
                for e in home.entries()? {
                    let (done, all) = review::progress(&records, &e.id);
                    if done < all && stats::status(&e, &records) == "analyzed" {
                        ids.push(e.id);
                    }
                }
                if ids.is_empty() {
                    println!("没有待复核的项目");
                    return Ok(());
                }
            }
            for p in &projects {
                push_unique(&mut ids, home.find(p)?.id);
            }
            let opt = Options {
                mode: Mode::Review,
                problems: vec![],
                review: true,
                fresh,
                jobs: jobs.into(),
            };
            run_analysis(&home, &ids, &opt, false)?;
        }
        Cmd::Synthesize {
            problems,
            pending,
            jobs,
            no_review,
            fresh,
        } => {
            let records = home.records()?;
            let mut ids = if pending {
                synth::pending(&records)
            } else {
                vec![]
            };
            for p in problems {
                if !records.iter().any(|r| r.kind == "problem" && r.id() == p) {
                    bail!("没有问题 {p}，或它还没有被分析过");
                }
                push_unique(&mut ids, p);
            }
            if ids.is_empty() {
                println!("没有待综合的问题");
                return Ok(());
            }
            run_synthesis(&home, &ids, jobs.into(), !no_review, fresh)?;
        }
        Cmd::Lineage { project, lineage } => {
            if !home::valid_id(&lineage) {
                bail!("谱系名不合法：{lineage}（只用小写字母、数字和连字符）");
            }
            let id = home.find(&project)?.id;
            let _project = home.lock_project(&id)?;
            let _lock = home.lock()?;
            let records = home.records()?;
            let r = records
                .iter()
                .find(|r| r.kind == "project" && r.id() == id)
                .with_context(|| format!("{id} 还没有分析"))?;
            let text = std::fs::read_to_string(&r.path)?;
            let text = stats::set_field(&text, "lineage", Some(&json!(lineage)))?;
            home::write_atomic(&r.path, &text)?;
            let mut e = home.find(&id)?;
            e.lineage = Some(lineage.clone());
            home.save(&e)?;
            stats::rebuild(&home)?;
            println!("{id} 的谱系设为 {lineage}，已重新计算共识");
        }
        Cmd::Usage { json } => {
            let list = agent::report(&home)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&list)?);
            } else if list.is_empty() {
                println!("还没有用量记录");
            } else {
                for v in &list {
                    let n = |k: &str| v[k].as_u64().unwrap_or(0);
                    println!(
                        "{:<28} {} 次调用（失败 {}），{} 分钟，输入 {} 万 token，输出 {:.1} 万 token，约 ${:.2}{}",
                        v["project"].as_str().unwrap_or(""),
                        n("calls"),
                        n("failed"),
                        n("seconds").div_ceil(60),
                        n("input_tokens") / 10000,
                        n("output_tokens") as f64 / 10000.0,
                        v["cost_usd"].as_f64().unwrap_or(0.0),
                        if n("unreported") > 0 { format!("（{} 次没有报告用量）", n("unreported")) } else { String::new() }
                    );
                }
                println!("费用由 agent 按 API 价格折算，订阅用户不会另外扣费");
            }
        }
        Cmd::List {
            domain,
            label,
            json,
        } => {
            let list = list_data(&home, domain.as_deref(), label.as_deref())?;
            if json {
                println!("{}", serde_json::to_string_pretty(&list)?);
            } else if list.is_empty() {
                println!("没有符合条件的项目");
            } else {
                for v in &list {
                    let ds: Vec<&str> = v["domains"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
                    println!(
                        "{:<10} 复核 {}/{}  {:<24} {:<32} {}",
                        t("status"),
                        v["reviewed"],
                        v["decisions"],
                        t("id"),
                        ds.join(","),
                        t("description")
                    );
                }
            }
        }
        Cmd::Show { id, json } => show(&home, &id, json)?,
        Cmd::Search {
            query,
            kind,
            domain,
            limit,
            json,
        } => {
            let kind = kind
                .and_then(|k| k.to_possible_value())
                .map(|v| v.get_name().to_string());
            let hits = search::run(&home, &query, kind.as_deref(), domain.as_deref(), limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&hits)?);
            } else if hits.is_empty() {
                println!("没有找到");
            } else {
                for h in &hits {
                    println!(
                        "[{}] {}\n    {}",
                        h["kind"].as_str().unwrap_or(""),
                        h["id"].as_str().unwrap_or(""),
                        h["summary"].as_str().unwrap_or("")
                    );
                }
            }
        }
        Cmd::Domains { json } => {
            let list = domains_data(&home)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&list)?);
            } else {
                for v in &list {
                    println!(
                        "{:>4}  {:<24} {}",
                        v["count"].as_u64().unwrap_or(0),
                        v["id"].as_str().unwrap_or(""),
                        v["name"].as_str().unwrap_or("")
                    );
                }
            }
        }
        Cmd::Classify {
            project,
            set,
            auto,
            all,
        } => {
            let _lock = home.lock()?;
            check_domains(&home, &set)?;
            let list = match (&project, all) {
                (Some(p), _) => vec![home.find(p)?],
                (None, true) => home.entries()?,
                _ => bail!("指定一个项目，或使用 --all"),
            };
            for mut e in list {
                if auto {
                    e.manual_domains = false;
                }
                if !set.is_empty() {
                    e.domains = set.clone();
                    e.manual_domains = true;
                }
                let hits = domain::apply(&home, &mut e)?;
                home.save(&e)?;
                println!("{}", e.id);
                print_domains(&e, &hits);
            }
            stats::rebuild(&home)?;
        }
        Cmd::Update { project } => {
            let id = home.find(&project)?.id;
            let _project = home.lock_project(&id)?;
            let mut new = home.find(&id)?;
            let meta = github::metadata(new.full_name())?;
            refresh(&mut new, &meta);
            let commit = github::checkout(new.full_name(), &home.clone_dir(&id), None)?;
            // 下载完才锁知识库，并重新读取：期间领域等可能被改过。
            let _lock = home.lock()?;
            let mut e = home.find(&id)?;
            let old = std::mem::replace(&mut e.commit, commit);
            refresh(&mut e, &meta);
            domain::apply(&home, &mut e)?;
            home.save(&e)?;
            analyze::sync_repo(&home, &e)?;
            stats::rebuild(&home)?;
            if old == e.commit {
                println!("{} 的代码没有变化，元数据已更新", e.id);
            } else {
                println!("{} 已更新到 {}", e.id, e.commit);
            }
            if stats::status(&e, &home.records()?) == "stale" {
                println!("已有分析针对旧版本。重新分析：unders analyze {}", e.id);
            }
        }
        Cmd::Remove { project } => {
            let e = home.find(&project)?;
            let _project = home.lock_project(&e.id)?;
            let _lock = home.lock()?;
            home.forget(&e.id)?;
            stats::rebuild(&home)?;
            println!(
                "已移除 {} 及本地代码；知识记录保留在 {}",
                e.id,
                home.knowledge().display()
            );
        }
        Cmd::Check { json } => {
            let records = home.records()?;
            let rep = check::run(&home, &records)?;
            let raw = records
                .iter()
                .filter(|r| r.kind == "decision" && !review::done(r))
                .count();
            let todo = synth::pending(&records);
            if json {
                let errs: Vec<Value> = rep
                    .errors
                    .iter()
                    .map(|(id, m)| json!({"id": id, "error": m}))
                    .collect();
                let out = json!({
                    "records": records.len(),
                    "errors": errs,
                    "evidence_checked": rep.evidence_checked,
                    "evidence_skipped": rep.evidence_skipped,
                    "unreviewed_decisions": raw,
                    "pending_synthesis": todo,
                });
                println!("{}", serde_json::to_string_pretty(&out)?);
                if !rep.errors.is_empty() {
                    bail!("校验未通过");
                }
                return Ok(());
            }
            for (id, m) in &rep.errors {
                println!("{id}：{m}");
            }
            println!(
                "{} 条记录，{} 处问题；核对了 {} 条代码证据",
                records.len(),
                rep.errors.len(),
                rep.evidence_checked
            );
            if rep.evidence_skipped > 0 {
                println!(
                    "另有 {} 条因本地没有对应版本的代码而未核对",
                    rep.evidence_skipped
                );
            }
            if raw > 0 {
                println!("另有 {raw} 条决策没有独立复核，可执行 unders review --pending");
            }
            if !todo.is_empty() {
                println!(
                    "{} 个问题有未综合的决策，可执行 unders synthesize --pending",
                    todo.len()
                );
            }
            print_kin(&home, &[])?;
            if !rep.errors.is_empty() {
                bail!("校验未通过");
            }
        }
        Cmd::Rebuild => {
            let _lock = home.lock()?;
            stats::rebuild(&home)?;
            println!("已更新共识、视图和索引");
        }
        Cmd::Init { refresh } => {
            let _lock = home.lock()?;
            home.init(refresh)?;
            stats::rebuild(&home)?;
            println!("数据目录：{}", home.root.display());
        }
        Cmd::InstallSkill {
            target,
            dir,
            list,
            uninstall,
        } => {
            if list {
                for s in skill::status()? {
                    let state = if s.installed {
                        format!("已安装（{}）", s.mode)
                    } else if s.detected {
                        "未安装（已探测到目录）".into()
                    } else {
                        "未安装".into()
                    };
                    println!("{:<10} {:<24} {}", s.target, state, s.path.display());
                }
            } else if uninstall {
                let removed = skill::uninstall(&target, &dir)?;
                if removed.is_empty() {
                    println!("没有找到可卸载的 skill");
                } else {
                    for p in removed {
                        println!("已移除 {}", p.display());
                    }
                }
            } else {
                for o in skill::install(&home, &target, &dir)? {
                    println!("已写入 [{}]（{}）：{}", o.target, o.mode, o.path.display());
                }
            }
        }
        Cmd::Mcp {
            print_config,
            install,
            target,
        } => {
            if print_config {
                println!("{}", mcp::print_config(&home)?);
            } else if install {
                let updated = mcp::install_config(&home, &target)?;
                if updated.is_empty() {
                    println!("未探测到可自动配置的 agent 目录；可用 unders mcp --print-config 手动配置");
                } else {
                    for p in updated {
                        println!("已写入 MCP 配置：{}", p.display());
                    }
                }
            } else {
                mcp::serve(&home)?;
            }
        }
        Cmd::Setup {
            mcp,
            agent,
            force_agent,
        } => {
            setup::run_setup(&home, mcp, agent.as_deref(), force_agent)?;
        }
        Cmd::Doctor { json } => {
            setup::run_doctor(&home, json)?;
        }
        Cmd::Guide { json } => {
            setup::print_guide(&home, json)?;
        }
    }
    Ok(())
}

pub(crate) fn list_data(home: &Home, domain: Option<&str>, label: Option<&str>) -> Result<Vec<Value>> {
    let records = home.records()?;
    Ok(home
        .entries()?
        .iter()
        .filter(|e| domain.is_none_or(|d| e.domains.iter().any(|x| x == d)))
        .filter(|e| label.is_none_or(|l| e.topics.iter().any(|x| x == l)))
        .map(|e| {
            let mut v = json!(e);
            v["status"] = json!(stats::status(e, &records));
            let (done, all) = review::progress(&records, &e.id);
            v["decisions"] = json!(all);
            v["reviewed"] = json!(done);
            v
        })
        .collect())
}

pub(crate) fn domains_data(home: &Home) -> Result<Vec<Value>> {
    let entries = home.entries()?;
    let mut out = vec![];
    for d in domain::load(home)? {
        let n = entries.iter().filter(|e| e.domains.contains(&d.id)).count();
        out.push(json!({"id": d.id, "name": d.name, "count": n}));
    }
    let n = entries
        .iter()
        .filter(|e| e.domains.iter().any(|d| d == domain::NONE))
        .count();
    if n > 0 {
        out.push(json!({"id": domain::NONE, "name": "未分类", "count": n}));
    }
    Ok(out)
}

pub(crate) fn show_data(home: &Home, id: &str) -> Result<Value> {
    let records = home.records()?;
    let entry = home.find(id).ok();
    let key = entry.as_ref().map_or(id, |e| e.id.as_str());
    let rec = records.iter().find(|r| r.id() == key);
    if rec.is_none() && entry.is_none() {
        bail!("没有找到 {id}。可以用 unders search 查找");
    }
    let decisions: Vec<&str> = records
        .iter()
        .filter(|r| {
            r.kind == "decision"
                && (r.str("project") == key
                    || r.str("problem") == key
                    || r.data["choices"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|c| c["pattern"] == key))
        })
        .map(|r| r.id())
        .collect();
    let status = entry.as_ref().map(|e| stats::status(e, &records));
    Ok(json!({
        "kind": rec.map_or("project", |r| r.kind.as_str()),
        "status": status,
        "entry": entry,
        "record": rec.map(|r| &r.data),
        "body": rec.map(|r| &r.body),
        "decisions": decisions,
    }))
}

fn show(home: &Home, id: &str, as_json: bool) -> Result<()> {
    if as_json {
        println!("{}", serde_json::to_string_pretty(&show_data(home, id)?)?);
        return Ok(());
    }
    let records = home.records()?;
    let entry = home.find(id).ok();
    let key = entry.as_ref().map_or(id, |e| e.id.as_str());
    let rec = records.iter().find(|r| r.id() == key);
    if rec.is_none() && entry.is_none() {
        bail!("没有找到 {id}。可以用 unders search 查找");
    }
    let decisions: Vec<&str> = records
        .iter()
        .filter(|r| {
            r.kind == "decision"
                && (r.str("project") == key
                    || r.str("problem") == key
                    || r.data["choices"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|c| c["pattern"] == key))
        })
        .map(|r| r.id())
        .collect();
    let status = entry.as_ref().map(|e| stats::status(e, &records));
    if let Some(e) = &entry {
        println!(
            "{}  {}\n{}\n领域：{}\n标签：{}\n语言：{}  许可：{}  星标：{}\n状态：{}  commit：{}\n",
            e.id,
            e.repo,
            e.description,
            e.domains.join("、"),
            e.topics.join("、"),
            e.language,
            e.license,
            e.stars,
            status.unwrap_or(""),
            e.commit
        );
    }
    if let Some(r) = rec {
        println!("{}", std::fs::read_to_string(&r.path)?);
    }
    if !decisions.is_empty() {
        println!("相关决策：\n  {}", decisions.join("\n  "));
    }
    Ok(())
}
