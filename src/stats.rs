//! 由 decision 计算共识，并生成视图、词表状态与 index.json。口径见 protocol/STATS.md。
use crate::{
    domain,
    home::{read_yaml, split, today, write_atomic, Entry, Home, Record},
    review, synth,
};
use anyhow::Result;
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
};

pub struct Facet {
    pub id: String,
    pub question: String,
    pub status: &'static str,
    pub sample: BTreeSet<String>,
    pub lineages: usize,
    /// 模式 → 采用它的谱系
    pub adopters: BTreeMap<String, BTreeSet<String>>,
    pub leading: Vec<String>,
}

fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn of<'a>(records: &'a [Record], kind: &'a str) -> impl Iterator<Item = &'a Record> {
    records.iter().filter(move |r| r.kind == kind)
}
fn adopted(support: &Value) -> bool {
    matches!(s(support), "default" | "opt-in")
}

pub fn facets(problem: &Record, records: &[Record]) -> Vec<Facet> {
    let lineage: BTreeMap<&str, &str> = of(records, "project")
        .map(|p| (p.id(), p.str("lineage")))
        .collect();
    items(&problem.data["facets"])
        .map(|f| {
            let (mut sample, mut lines) = (BTreeSet::new(), BTreeSet::new());
            let mut adopters: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for d in of(records, "decision").filter(|d| d.data["problem"] == problem.data["id"]) {
                let pid = d.str("project");
                let line = lineage.get(pid).copied().unwrap_or(pid).to_string();
                let choices: Vec<_> = items(&d.data["choices"])
                    .filter(|c| c["facet"] == f["id"])
                    .collect();
                let counted = match d.str("status") {
                    "absent" => true,
                    "adopted" => !choices.is_empty(),
                    _ => false,
                };
                if !counted {
                    continue;
                }
                sample.insert(pid.to_string());
                lines.insert(line.clone());
                for c in choices.iter().filter(|c| adopted(&c["support"])) {
                    adopters
                        .entry(s(&c["pattern"]).into())
                        .or_default()
                        .insert(line.clone());
                }
            }
            let n = lines.len();
            let leading: Vec<String> = adopters
                .iter()
                .filter(|(_, a)| n >= 3 && a.len() * 3 >= n * 2)
                .map(|(k, _)| k.clone())
                .collect();
            let status = match (n, leading.is_empty()) {
                (0..=2, _) => "insufficient",
                (_, true) => "contested",
                _ => "consensus",
            };
            Facet {
                id: s(&f["id"]).into(),
                question: s(&f["question"]).into(),
                status,
                sample,
                lineages: n,
                adopters,
                leading,
            }
        })
        .collect()
}

pub fn status(e: &Entry, records: &[Record]) -> &'static str {
    match of(records, "project").find(|p| p.id() == e.id) {
        None => "collected",
        Some(p) if p.str("commit") == e.commit => "analyzed",
        _ => "stale",
    }
}

/// 按文本替换一个顶层字段。只是尝试，结果要由 `settle` 核对。
fn replace_block(text: &str, key: &str, block: &str) -> Option<String> {
    let start = text.find(&format!("\n{key}:"))? + 1;
    let rest = &text[start..];
    let first = rest.find('\n')? + 1;
    let mut end = start + first;
    for line in rest[first..].split_inclusive('\n') {
        if !line.starts_with([' ', '-']) || line.starts_with("---") {
            break;
        }
        end += line.len();
    }
    Some(format!("{}{}{}", &text[..start], block, &text[end..]))
}

/// `tried` 解析后恰好是 `want` 且正文未变就采用它，以保留原有排版；
/// 否则按 `want` 重写整段 frontmatter。YAML 写法很多，文本替换不能单独信任。
pub fn settle(text: &str, want: &Value, tried: Option<String>) -> Result<String> {
    let (_, body) = split(text)?;
    if let Some(t) = tried {
        if let Ok((front, b)) = split(&t) {
            let same = serde_yaml_ng::from_str::<Value>(&front).is_ok_and(|v| v == *want);
            if same && b == body {
                return Ok(t);
            }
        }
    }
    Ok(format!(
        "---\n{}---\n{body}",
        serde_yaml_ng::to_string(want)?
    ))
}

/// 合成一行，便于在 frontmatter 里阅读。
pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 写入一个顶层字段；`block` 是形如 `key: ...` 的完整 YAML。
fn set_yaml(text: &str, key: &str, block: &str) -> Result<String> {
    let text = text.replace("\r\n", "\n");
    let (front, _) = split(&text)?;
    let mut want: Value = serde_yaml_ng::from_str(&front)?;
    let value: Value = serde_yaml_ng::from_str(block)?;
    want[key] = value[key].clone();
    let tried = replace_block(&text, key, block).or_else(|| {
        let end = text.find("\n---\n")? + 1;
        Some(format!("{}{block}{}", &text[..end], &text[end..]))
    });
    settle(&text, &want, tried)
}

/// 写入或清除 frontmatter 的一个顶层字段，其余内容尽量逐字保留。
pub fn set_field(text: &str, key: &str, value: Option<&Value>) -> Result<String> {
    if let Some(v) = value {
        return set_yaml(text, key, &serde_yaml_ng::to_string(&json!({ key: v }))?);
    }
    let text = text.replace("\r\n", "\n");
    let (front, _) = split(&text)?;
    let mut want: Value = serde_yaml_ng::from_str(&front)?;
    let gone = want.as_object_mut().and_then(|m| m.shift_remove(key));
    if gone.is_none() {
        return Ok(text);
    }
    settle(&text, &want, replace_block(&text, key, ""))
}

fn update_consensus(p: &Record, fs_: &[Facet]) -> Result<()> {
    let new: Vec<Value> = fs_
        .iter()
        .map(|f| json!({"facet": f.id, "status": f.status, "sample": f.sample, "leading": f.leading}))
        .collect();
    let new = Value::Array(new);
    if p.data["consensus"]["facets"] == new {
        return Ok(());
    }
    let day = today();
    let block = serde_yaml_ng::to_string(&json!({"consensus": {"as_of": day, "facets": new}}))?;
    // 日期加引号：有的 YAML 解析器会把它读成日期类型，过不了 schema。
    let block = block.replace(&format!("as_of: {day}\n"), &format!("as_of: '{day}'\n"));
    let text = fs::read_to_string(&p.path)?;
    write_atomic(&p.path, &set_yaml(&text, "consensus", &block)?)
}

pub fn write_vocab(path: &std::path::Path, list: &Value) -> Result<()> {
    const HEAD: &str =
        "# 可增长的词表；规则见 protocol/SPEC.md 第 8 节。状态由 uh rebuild 更新。\n";
    write_atomic(path, &format!("{HEAD}{}", serde_yaml_ng::to_string(list)?))
}

/// 登记新词并更新状态：被两个以上谱系使用后转为 accepted。已有的别名等字段保留。
fn vocab(home: &Home, name: &str, found: Vec<(Value, usize)>) -> Result<Value> {
    let path = home.root.join(format!("protocol/vocab/{name}.yaml"));
    let mut list = read_yaml(&path)?.as_array().cloned().unwrap_or_default();
    let before = list.clone();
    for (mut item, uses) in found {
        let status = if uses >= 2 { "accepted" } else { "proposed" };
        match list.iter_mut().find(|x| x["id"] == item["id"]) {
            Some(x) => x["status"] = json!(status),
            None => {
                item["status"] = json!(status);
                item["aliases"] = json!([]);
                list.push(item);
            }
        }
    }
    let list = Value::Array(list);
    if list != Value::Array(before) {
        write_vocab(&path, &list)?;
    }
    Ok(list)
}

fn cell(t: &str) -> String {
    t.replace('|', "\\|").replace('\n', " ")
}

pub fn rebuild(home: &Home) -> Result<()> {
    let records = home.records()?;
    let entries = home.entries()?;
    let domains = domain::load(home)?;
    let kind = |k: &'static str| of(&records, k);
    let name = |k: &'static str, id: &str| -> String {
        kind(k)
            .find(|r| r.id() == id)
            .map_or(id.into(), |r| r.str("name").into())
    };
    let doms = |pid: &str| -> Vec<String> {
        entries
            .iter()
            .find(|e| e.id == pid)
            .map_or(vec![], |e| e.domains.clone())
    };
    let lineage = |pid: &str| -> String {
        kind("project")
            .find(|p| p.id() == pid)
            .map_or(pid.into(), |p| p.str("lineage").into())
    };
    let users = |test: &dyn Fn(&Record) -> bool| -> usize {
        kind("decision")
            .filter(|d| test(d))
            .map(|d| lineage(d.str("project")))
            .collect::<BTreeSet<_>>()
            .len()
    };

    let mut stats: BTreeMap<String, Vec<Facet>> = BTreeMap::new();
    for p in kind("problem") {
        let f = facets(p, &records);
        update_consensus(p, &f)?;
        stats.insert(p.id().into(), f);
    }

    let pats = kind("pattern")
        .map(|p| {
            let n = users(&|d| {
                items(&d.data["choices"])
                    .any(|c| c["pattern"] == p.data["id"] && adopted(&c["support"]))
            });
            let facet = format!("{}/{}", p.str("problem"), p.str("facet"));
            (
                json!({"id": p.id(), "name": p.str("name"), "facet": facet}),
                n,
            )
        })
        .collect();
    vocab(home, "patterns", pats)?;
    let probs = kind("problem")
        .map(|p| {
            let used: Vec<_> = kind("decision")
                .filter(|d| d.data["problem"] == p.data["id"])
                .collect();
            let ds: BTreeSet<String> = used.iter().flat_map(|d| doms(d.str("project"))).collect();
            let n = users(&|d| d.data["problem"] == p.data["id"] && d.str("status") != "unknown");
            (
                json!({"id": p.id(), "name": p.str("name"), "domains": ds}),
                n,
            )
        })
        .collect();
    let problem_vocab = vocab(home, "problems", probs)?;
    let mut tags: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in &records {
        for t in items(&r.data["tags"]) {
            let e = tags.entry(s(t).into()).or_default();
            match r.kind.as_str() {
                "project" => e.insert(lineage(r.id())),
                "decision" => e.insert(lineage(r.str("project"))),
                _ => false,
            };
        }
    }
    let tags = tags
        .into_iter()
        .map(|(t, u)| (json!({"id": t, "name": t}), u.len()))
        .collect();
    vocab(home, "tags", tags)?;

    let views = home.knowledge().join("views");
    const NOTE: &str =
        "> 由 `uh rebuild` 生成，不要手改；不一致时以 `knowledge/decisions/` 为准。\n";
    let support = |c: &Value| match s(&c["support"]) {
        "default" => "默认",
        "opt-in" => "可选",
        _ => "可拼装",
    };

    // 对比矩阵与局限
    let mut cmp = format!("# 跨项目对比矩阵\n\n{NOTE}\n「默认」和「可选」算采用，「可拼装」不算。结论只代表列出的项目。\n");
    let mut lim =
        format!("# 局限汇总\n\n{NOTE}\n设计时把它当检查清单：你的场景会不会触发左列的条件？\n");
    let mut idx = format!(
        "# 模式索引\n\n{NOTE}\n先选问题，再对照适用与不适用条件，最后读采用该模式的决策记录。\n"
    );
    for p in kind("problem") {
        let ds: Vec<_> = kind("decision")
            .filter(|d| d.data["problem"] == p.data["id"])
            .collect();
        write!(
            cmp,
            "\n## [{0}](../problems/{1}.md)\n\n| 子问题 |",
            p.str("name"),
            p.id()
        )?;
        for d in &ds {
            write!(
                cmp,
                " [{}](../decisions/{}.md){} |",
                cell(&name("project", d.str("project"))),
                d.id(),
                if review::done(d) {
                    ""
                } else {
                    "（未复核）"
                }
            )?;
        }
        writeln!(cmp, " 状态 |\n|{}", "---|".repeat(ds.len() + 2))?;
        for f in &stats[p.id()] {
            write!(cmp, "| {} |", cell(&f.question))?;
            for d in &ds {
                let mut c: Vec<String> = items(&d.data["choices"])
                    .filter(|c| c["facet"] == f.id.as_str())
                    .map(|c| match s(&c["pattern"]) {
                        "none" => "无".into(),
                        x => format!(
                            "[{}](../patterns/{x}.md)（{}）",
                            cell(&name("pattern", x)),
                            support(c)
                        ),
                    })
                    .collect();
                if c.is_empty() {
                    c.push(
                        if d.str("status") == "absent" {
                            "无"
                        } else {
                            "未查清"
                        }
                        .into(),
                    );
                }
                write!(cmp, " {} |", c.join("<br>"))?;
            }
            let lead: Vec<String> = f
                .leading
                .iter()
                .map(|l| {
                    format!(
                        "{} {}/{}",
                        name("pattern", l),
                        f.adopters[l].len(),
                        f.lineages
                    )
                })
                .collect();
            match f.status {
                "consensus" => writeln!(cmp, " 有共识：{} |", lead.join("、"))?,
                "contested" => writeln!(cmp, " 有分歧（{} 个样本） |", f.lineages)?,
                _ => writeln!(cmp, " 样本不足（{}） |", f.lineages)?,
            }

            writeln!(
                idx,
                "\n## {}：{}\n\n| 模式 | 适用 | 不适用 | 采用 | 可拼装 |\n|---|---|---|---|---|",
                p.str("name"),
                f.question
            )?;
            for pat in kind("pattern")
                .filter(|x| x.data["problem"] == p.data["id"] && x.data["facet"] == f.id.as_str())
            {
                let join =
                    |k: &str| cell(&items(&pat.data[k]).map(s).collect::<Vec<_>>().join("；"));
                let who = |yes: bool| {
                    let v: Vec<String> = ds
                        .iter()
                        .flat_map(|d| items(&d.data["choices"]).map(move |c| (d, c)))
                        .filter(|(_, c)| {
                            c["pattern"] == pat.data["id"] && adopted(&c["support"]) == yes
                        })
                        .map(|(d, c)| {
                            let mark = if s(&c["support"]) == "default" {
                                "（默认）"
                            } else {
                                ""
                            };
                            format!("{}{mark}", cell(&name("project", d.str("project"))))
                        })
                        .collect();
                    if v.is_empty() {
                        "—".into()
                    } else {
                        v.join("、")
                    }
                };
                writeln!(
                    idx,
                    "| [{}](../patterns/{}.md) | {} | {} | {} | {} |",
                    cell(pat.str("name")),
                    pat.id(),
                    join("use_when"),
                    join("avoid_when"),
                    who(true),
                    who(false)
                )?;
            }
        }
        writeln!(
            lim,
            "\n## {}\n\n| 条件 | 后果 | 项目 | 最强证据 |\n|---|---|---|---|",
            p.str("name")
        )?;
        for d in &ds {
            for l in items(&d.data["limitations"]) {
                let levels: Vec<&str> = items(&d.data["evidence"])
                    .filter(|e| items(&l["evidence"]).any(|i| *i == e["id"]))
                    .map(|e| s(&e["level"]))
                    .collect();
                let best = [
                    ("code", "代码"),
                    ("doc", "文档"),
                    ("history", "issue 报告"),
                    ("inference", "推断"),
                ]
                .iter()
                .find(|(k, _)| levels.contains(k))
                .map_or("—", |x| x.1);
                writeln!(
                    lim,
                    "| {} | {} | [{}](../decisions/{}.md) | {best} |",
                    cell(s(&l["when"])),
                    cell(s(&l["then"])),
                    cell(&name("project", d.str("project"))),
                    d.id()
                )?;
            }
        }
    }

    // 领域视图
    let mut dv = format!("# 按领域浏览\n\n{NOTE}");
    let zh = |st: &str| match st {
        "analyzed" => "已分析",
        "stale" => "代码已更新，待重新分析",
        _ => "仅收集",
    };
    let ids: Vec<(&str, &str)> = domains
        .iter()
        .map(|d| (d.id.as_str(), d.name.as_str()))
        .chain([(domain::NONE, "未分类")])
        .collect();
    for (id, title) in ids {
        let list: Vec<&Entry> = entries
            .iter()
            .filter(|e| e.domains.iter().any(|d| d == id))
            .collect();
        if list.is_empty() {
            continue;
        }
        writeln!(
            dv,
            "\n## {title}（{id}）\n\n| 项目 | 说明 | 标签 | 状态 |\n|---|---|---|---|"
        )?;
        for e in list {
            let st = status(e, &records);
            let title = if st == "collected" {
                format!("[{}]({})", e.id, e.repo)
            } else {
                format!("[{0}](../projects/{0}.md)", e.id)
            };
            writeln!(
                dv,
                "| {title} | {} | {} | {} |",
                cell(&e.description),
                e.topics.join(", "),
                zh(st)
            )?;
        }
        let open: Vec<&str> = items(&problem_vocab)
            .filter(|p| items(&p["domains"]).any(|d| d == id) && !stats.contains_key(s(&p["id"])))
            .map(|p| s(&p["name"]))
            .collect();
        if !open.is_empty() {
            writeln!(dv, "\n待分析的问题：{}", open.join("、"))?;
        }
    }

    // 给 agent 的索引
    let brief = |r: &Record, keys: &[&str]| -> Value {
        let mut m = Map::new();
        for k in keys {
            m.insert((*k).into(), r.data[*k].clone());
        }
        m.insert(
            "path".into(),
            json!(r.path.strip_prefix(&home.root).unwrap_or(&r.path)),
        );
        Value::Object(m)
    };
    let index = json!({
        "note": "由 uh rebuild 生成。用法见 AGENTS.md",
        "domains": domains.iter().map(|d| json!({"id": d.id, "name": d.name,
            "projects": entries.iter().filter(|e| e.domains.contains(&d.id)).map(|e| &e.id).collect::<Vec<_>>()}))
            .filter(|d| d["projects"] != json!([])).collect::<Vec<_>>(),
        "projects": entries.iter().map(|e| {
            let mut v = json!(e);
            v["status"] = json!(status(e, &records));
            if let Some(p) = kind("project").find(|p| p.id() == e.id) {
                v["metaphor"] = p.data["metaphor"].clone();
                v["analyzed_commit"] = p.data["commit"].clone();
                v["path"] = json!(format!("knowledge/projects/{}.md", e.id));
            }
            v
        }).collect::<Vec<_>>(),
        "problems": kind("problem").map(|p| {
            let mut v = brief(p, &["id", "name", "scenario"]);
            v["needs_synthesis"] = json!(synth::is_pending(&records, p));
            v["facets"] = stats[p.id()].iter().map(|f| json!({"id": f.id, "question": f.question,
                "status": f.status, "samples": f.lineages, "leading": f.leading})).collect();
            v
        }).collect::<Vec<_>>(),
        "decisions": kind("decision").map(|d| {
            let mut v = brief(d, &["id", "project", "problem", "status", "summary", "confidence"]);
            v["reviewed"] = json!(review::done(d));
            v
        }).collect::<Vec<_>>(),
        "patterns": kind("pattern").map(|p| {
            let mut v = brief(p, &["id", "name", "problem", "facet", "intent", "use_when", "avoid_when"]);
            v["adopted_by"] = json!(stats.get(p.str("problem")).into_iter().flatten()
                .find(|f| f.id == p.str("facet")).and_then(|f| f.adopters.get(p.id())));
            v
        }).collect::<Vec<_>>(),
    });
    for (f, t) in [
        ("comparison.md", cmp),
        ("limitations.md", lim),
        ("pattern-index.md", idx),
        ("domains.md", dv),
        ("learn.md", crate::learn::render_view(&records)),
    ] {
        write_atomic(&views.join(f), &t)?;
    }
    write_atomic(
        &home.root.join("index.json"),
        &(serde_json::to_string_pretty(&index)? + "\n"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rec(kind: &str, data: Value) -> Record {
        Record {
            kind: kind.into(),
            path: "x".into(),
            data,
            body: String::new(),
        }
    }
    fn dec(p: &str, status: &str, choices: Value) -> Record {
        rec(
            "decision",
            json!({"id": p, "project": p, "problem": "q", "status": status, "choices": choices}),
        )
    }
    fn c(pattern: &str, support: &str) -> Value {
        json!([{"facet": "f", "pattern": pattern, "support": support}])
    }
    fn run(ds: Vec<Record>, lineage: &[(&str, &str)]) -> (&'static str, usize, Vec<String>) {
        let q = rec(
            "problem",
            json!({"id": "q", "facets": [{"id": "f", "question": "?"}]}),
        );
        let mut all = ds;
        all.extend(
            lineage
                .iter()
                .map(|(p, l)| rec("project", json!({"id": p, "lineage": l}))),
        );
        let f = facets(&q, &all).remove(0);
        (f.status, f.lineages, f.leading)
    }
    #[test]
    fn two_thirds_is_consensus() {
        let r = run(
            vec![
                dec("a", "adopted", c("x", "default")),
                dec("b", "adopted", c("x", "opt-in")),
                dec("c", "adopted", c("y", "default")),
            ],
            &[],
        );
        assert_eq!(r, ("consensus", 3, vec!["x".to_string()]));
    }
    #[test]
    fn composable_stays_in_denominator() {
        let r = run(
            vec![
                dec("a", "adopted", c("x", "default")),
                dec("b", "adopted", c("x", "composable")),
                dec("c", "adopted", c("y", "default")),
            ],
            &[],
        );
        assert_eq!(r, ("contested", 3, vec![]));
    }
    #[test]
    fn absent_counts_unknown_and_unanswered_do_not() {
        let r = run(
            vec![
                dec("a", "adopted", c("x", "default")),
                dec("b", "absent", json!([])),
                dec("c", "unknown", json!([])),
                dec("d", "adopted", json!([])),
            ],
            &[],
        );
        assert_eq!(r, ("insufficient", 2, vec![]));
    }
    #[test]
    fn same_lineage_is_one_sample() {
        let r = run(
            vec![
                dec("a", "adopted", c("x", "default")),
                dec("b", "adopted", c("x", "default")),
                dec("c", "adopted", c("x", "default")),
            ],
            &[("a", "l"), ("b", "l")],
        );
        assert_eq!(r.1, 2);
    }
    #[test]
    fn consensus_block_is_replaced_exactly() {
        let t = "---\nid: q\nconsensus:\n  as_of: 'x'\n  facets:\n    - a: 1\ntags: []\n---\n\nconsensus: 正文\n";
        assert_eq!(
            replace_block(t, "consensus", "consensus: N\n").unwrap(),
            "---\nid: q\nconsensus: N\ntags: []\n---\n\nconsensus: 正文\n"
        );
        let last = "---\nid: q\nconsensus:\n  a: 1\n---\nbody\n";
        assert_eq!(
            replace_block(last, "consensus", "consensus: N\n").unwrap(),
            "---\nid: q\nconsensus: N\n---\nbody\n"
        );
    }
}
