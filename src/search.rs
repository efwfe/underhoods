//! 关键词检索。
use crate::{
    domain::has_word,
    home::{read_yaml, Home, Record},
};
use anyhow::Result;
use serde_json::{json, Value};

/// 返回按相关度排序的结果；命中词越多越靠前。
pub fn run(
    home: &Home,
    query: &str,
    kind: Option<&str>,
    domain: Option<&str>,
    limit: usize,
) -> Result<Vec<Value>> {
    let words: Vec<&str> = query.split_whitespace().collect();
    let entries = home.entries()?;
    let records = home.records()?;
    let vocab = read_yaml(&home.root.join("protocol/vocab/problems.yaml"))?;
    let in_domain = |r: &Record| -> bool {
        let Some(want) = domain else { return true };
        let by_project = |id: &str| {
            entries
                .iter()
                .any(|e| e.id == id && e.domains.iter().any(|d| d == want))
        };
        let by_problem = |id: &str| {
            vocab.as_array().into_iter().flatten().any(|p| {
                p["id"] == id
                    && p["domains"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|d| d == want)
            })
        };
        match r.kind.as_str() {
            "project" => by_project(r.id()),
            "decision" => by_project(r.str("project")),
            "problem" => by_problem(r.id()),
            _ => by_problem(r.str("problem")),
        }
    };
    let rate = |title: &str, front: &str, body: &str| -> (usize, u32) {
        let each: Vec<u32> = words
            .iter()
            .map(|w| {
                5 * u32::from(has_word(title, w))
                    + 2 * u32::from(has_word(front, w))
                    + u32::from(has_word(body, w))
            })
            .collect();
        (each.iter().filter(|n| **n > 0).count(), each.iter().sum())
    };
    let mut hits: Vec<((usize, u32), Value)> = vec![];
    for r in records
        .iter()
        .filter(|r| kind.is_none_or(|k| k == r.kind) && in_domain(r))
    {
        let entry = entries
            .iter()
            .find(|e| r.kind == "project" && e.id == r.id());
        let extra = entry.map_or(String::new(), |e| {
            format!("{} {}", e.description, e.topics.join(" "))
        });
        let front = format!("{extra} {}", text(&r.data));
        let score = rate(&format!("{} {}", r.id(), r.str("name")), &front, &r.body);
        if score.0 > 0 {
            let summary = ["intent", "summary", "scenario", "metaphor"]
                .iter()
                .map(|k| r.str(k))
                .find(|x| !x.is_empty());
            hits.push((score, json!({"kind": r.kind, "id": r.id(), "name": r.str("name"), "summary": summary, "path": r.path})));
        }
    }
    // 只收集、还没分析的项目也能搜到。
    for e in &entries {
        let known = records
            .iter()
            .any(|r| r.kind == "project" && r.id() == e.id);
        if known
            || kind.is_some_and(|k| k != "project")
            || domain.is_some_and(|d| !e.domains.iter().any(|x| x == d))
        {
            continue;
        }
        let score = rate(
            &e.id,
            &format!("{} {}", e.description, e.topics.join(" ")),
            "",
        );
        if score.0 > 0 {
            hits.push((score, json!({"kind": "project", "id": e.id, "name": e.full_name(), "summary": e.description, "path": null})));
        }
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    Ok(hits.into_iter().take(limit).map(|h| h.1).collect())
}

/// 收集所有字符串值，不含键名和链接。
fn text(v: &Value) -> String {
    match v {
        Value::String(s) if !s.starts_with("https://") => s.clone(),
        Value::Array(a) => a.iter().map(text).collect::<Vec<_>>().join(" "),
        Value::Object(o) => o.values().map(text).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}
