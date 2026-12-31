//! 记录校验：结构、引用关系、证据是否真实存在。
use crate::{
    github::git,
    home::{valid_id, Home, Record, KINDS},
};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Report {
    /// (记录 id, 问题)
    pub errors: Vec<(String, String)>,
    pub evidence_checked: usize,
    pub evidence_skipped: usize,
}

fn strs(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}
fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// 解析 `https://github.com/o/r/blob/<sha>/<path>#L1-L9`。
fn permalink(url: &str) -> Option<(String, String, String, usize, usize)> {
    let rest = url.strip_prefix("https://github.com/")?;
    let (loc, frag) = rest.split_once('#').unwrap_or((rest, ""));
    let mut p = loc.splitn(5, '/');
    let (owner, repo, blob, sha, path) = (p.next()?, p.next()?, p.next()?, p.next()?, p.next()?);
    if blob != "blob" {
        return None;
    }
    let (a, b) = if frag.is_empty() {
        (0, 0)
    } else {
        let mut n = frag.split('-').map(|x| x.trim_start_matches('L').parse());
        let a = n.next()?.ok()?;
        (a, n.next().map_or(Some(a), |x| x.ok())?)
    };
    Some((format!("{owner}/{repo}"), sha.into(), path.into(), a, b))
}

pub fn run(home: &Home, records: &[Record]) -> Result<Report> {
    let mut rep = Report::default();
    let mut schemas = HashMap::new();
    for kind in KINDS {
        let p = home
            .root
            .join(format!("protocol/schema/{kind}.schema.json"));
        let text = std::fs::read_to_string(&p)
            .with_context(|| format!("无法读取 {}，可执行 unders init --refresh", p.display()))?;
        let schema: Value = serde_json::from_str(&text)?;
        let v = jsonschema::validator_for(&schema)
            .map_err(|e| anyhow::anyhow!("schema 无效 {}：{e}", p.display()))?;
        schemas.insert(kind, v);
    }
    let by_id: HashMap<(&str, &str), &Record> = records
        .iter()
        .map(|r| ((r.kind.as_str(), r.id()), r))
        .collect();
    // 同一文件常被多次引用，缓存行数。
    let mut lines: HashMap<(String, String, String), Option<usize>> = HashMap::new();

    for r in records {
        let name = r.path.file_stem().unwrap_or_default().to_string_lossy();
        let mut errs: Vec<String> = vec![];
        for e in schemas[r.kind.as_str()].iter_errors(&r.data) {
            let msg: String = e.to_string().chars().take(200).collect();
            errs.push(format!("结构：{} {msg}", e.instance_path));
        }
        if !valid_id(&name.replace("--", "-")) || r.id() != name {
            errs.push(format!("文件名 {name} 与 id {} 不一致或不合法", r.id()));
        }
        if r.kind == "pattern" {
            let known = by_id
                .get(&("problem", r.str("problem")))
                .is_some_and(|p| items(&p.data["facets"]).any(|f| f["id"] == r.data["facet"]));
            if !known {
                errs.push("problem 或 facet 不存在".into());
            }
        }
        let mut project = None;
        if r.kind == "decision" {
            decision(r, &by_id, &mut errs);
            project = by_id.get(&("project", r.str("project"))).copied();
        } else if r.kind == "project" {
            project = Some(r);
            cited(
                r,
                items(&r.data["invariants"]).flat_map(|i| strs(&i["evidence"])),
                false,
                &mut errs,
            );
        }
        if let Some(p) = project {
            evidence(home, r, p, &mut lines, &mut rep, &mut errs)?;
        }
        let id = format!("{} {}", r.kind, name);
        rep.errors.extend(errs.into_iter().map(|e| (id.clone(), e)));
    }
    Ok(rep)
}

/// 引用的证据必须存在；决策里还不允许有没被引用的证据。
fn cited<'a>(
    r: &Record,
    refs: impl Iterator<Item = &'a str>,
    strict: bool,
    errs: &mut Vec<String>,
) {
    let refs: HashSet<&str> = refs.collect();
    let mut have = HashSet::new();
    for e in items(&r.data["evidence"]) {
        let id = e["id"].as_str().unwrap_or("");
        if !have.insert(id) {
            errs.push(format!("证据 id 重复：{id}"));
        }
        if strict && !refs.contains(id) {
            errs.push(format!("证据 {id} 没有被任何结论引用"));
        }
    }
    for id in refs.difference(&have) {
        errs.push(format!("引用了不存在的证据 {id}"));
    }
}

fn decision(r: &Record, by_id: &HashMap<(&str, &str), &Record>, errs: &mut Vec<String>) {
    let d = &r.data;
    if r.id() != format!("{}--{}", r.str("project"), r.str("problem")) {
        errs.push("id 应为 <project>--<problem>".into());
    }
    if !by_id.contains_key(&("project", r.str("project"))) {
        errs.push(format!("project 不存在：{}", r.str("project")));
    }
    let problem = by_id.get(&("problem", r.str("problem")));
    if problem.is_none() {
        errs.push(format!("problem 不存在：{}", r.str("problem")));
    }
    for c in items(&d["choices"]) {
        if let Some(p) = problem {
            if !items(&p.data["facets"]).any(|f| f["id"] == c["facet"]) {
                errs.push(format!("facet 不存在：{}", c["facet"]));
            }
        }
        let pat = c["pattern"].as_str().unwrap_or("");
        if pat == "none" {
            continue;
        }
        match by_id.get(&("pattern", pat)) {
            None => errs.push(format!("pattern 不存在：{pat}")),
            Some(p) if p.data["problem"] != d["problem"] || p.data["facet"] != c["facet"] => {
                errs.push(format!("pattern {pat} 不属于子问题 {}", c["facet"]))
            }
            _ => {}
        }
    }
    let refs = strs(&d["rationale"]["evidence"])
        .chain(items(&d["choices"]).flat_map(|c| strs(&c["evidence"])))
        .chain(items(&d["limitations"]).flat_map(|l| strs(&l["evidence"])));
    // absent 与 unknown 没有选择和局限，证据只说明查过哪里。
    cited(r, refs, r.str("status") == "adopted", errs);
}

fn evidence(
    home: &Home,
    r: &Record,
    project: &Record,
    lines: &mut HashMap<(String, String, String), Option<usize>>,
    rep: &mut Report,
    errs: &mut Vec<String>,
) -> Result<()> {
    let repo = project
        .str("repo")
        .trim_start_matches("https://github.com/");
    let commit = project.str("commit");
    let pid = project.id().to_string();
    for e in items(&r.data["evidence"]) {
        let (id, level) = (&e["id"], e["level"].as_str().unwrap_or(""));
        let url = e["url"].as_str().unwrap_or("");
        if level == "history" && !url.starts_with(&format!("https://github.com/{repo}/")) {
            errs.push(format!("证据 {id} 指向别的仓库"));
        }
        if level != "code" && level != "doc" {
            continue;
        }
        let Some((o, sha, path, a, b)) = permalink(url) else {
            errs.push(format!("证据 {id} 的链接无法解析"));
            continue;
        };
        if !o.eq_ignore_ascii_case(repo) || sha != commit {
            errs.push(format!("证据 {id} 没有指向 {repo} 的 commit {commit}"));
            continue;
        }
        let dir = home.clone_dir(&pid);
        // 直接读 git 对象而不是工作区文件，工作区被改动也不影响核对。
        if !valid_id(&pid)
            || !dir.join(".git").exists()
            || git(&dir, &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_err()
        {
            rep.evidence_skipped += 1;
            continue;
        }
        rep.evidence_checked += 1;
        let n = lines
            .entry((pid.clone(), sha.clone(), path.clone()))
            .or_insert_with(|| {
                git(&dir, &["show", &format!("{sha}:{path}")])
                    .ok()
                    .map(|t| t.lines().count())
            });
        match n {
            None => errs.push(format!("证据 {id} 的文件不存在：{path}")),
            Some(n) if b < a || b > *n => {
                errs.push(format!("证据 {id} 的行号 {a}-{b} 超出 {path}（共 {n} 行）"))
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::permalink;
    #[test]
    fn permalinks() {
        let p = permalink("https://github.com/o/r/blob/abc/src/a.rs#L3-L9").unwrap();
        assert_eq!(p, ("o/r".into(), "abc".into(), "src/a.rs".into(), 3, 9));
        assert_eq!(
            permalink("https://github.com/o/r/blob/abc/a#L3").unwrap().4,
            3
        );
        assert_eq!(
            permalink("https://github.com/o/r/blob/abc/README.md")
                .unwrap()
                .3,
            0
        );
        assert!(permalink("https://github.com/o/r/tree/abc/a").is_none());
        assert!(permalink("https://github.com/o/r/blob/abc/a#Lx").is_none());
    }
}
