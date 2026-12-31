//! 按 GitHub 标签、描述与 README 把项目归入领域。
use crate::home::{read_yaml, Entry, Home};
use anyhow::Result;
use serde::Deserialize;
use std::fs;

pub const NONE: &str = "uncategorized";

#[derive(Deserialize)]
pub struct Domain {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

pub struct Hit {
    pub id: String,
    pub score: u32,
    pub reasons: Vec<String>,
}

pub fn load(home: &Home) -> Result<Vec<Domain>> {
    Ok(serde_json::from_value(read_yaml(
        &home.root.join("domains.yaml"),
    )?)?)
}

/// 英文按整词匹配，避免 `ui` 命中 `build`；中文直接查子串。
pub fn has_word(text: &str, word: &str) -> bool {
    let (text, word) = (text.to_lowercase(), word.to_lowercase());
    if word.is_empty() {
        return false;
    }
    let edge = |c: Option<char>| !c.is_some_and(|c| c.is_ascii_alphanumeric());
    text.match_indices(&word).any(|(i, m)| {
        !word.is_ascii()
            || (edge(text[..i].chars().next_back()) && edge(text[i + m.len()..].chars().next()))
    })
}

pub fn classify(domains: &[Domain], topics: &[String], about: &str, readme: &str) -> Vec<Hit> {
    let score = |use_readme: bool| -> Vec<Hit> {
        let mut hits: Vec<Hit> = domains
            .iter()
            .filter_map(|d| {
                let mut hit = Hit {
                    id: d.id.clone(),
                    score: 0,
                    reasons: vec![],
                };
                for t in topics.iter().filter(|t| d.topics.contains(t)) {
                    hit.score += 3;
                    hit.reasons.push(format!("标签 {t}"));
                }
                let (text, label) = if use_readme {
                    (readme, "README")
                } else {
                    (about, "描述")
                };
                for k in d.keywords.iter().filter(|k| has_word(text, k)) {
                    hit.score += 1;
                    hit.reasons.push(format!("{label}“{k}”"));
                }
                (hit.score > 0).then_some(hit)
            })
            .collect();
        hits.sort_by_key(|h| std::cmp::Reverse(h.score));
        hits
    };
    let mut hits = score(false);
    if hits.is_empty() {
        hits = score(true);
    }
    // 只留下与最高分接近的领域，最多三个，免得一个零散标签就多出一类。
    let top = hits.first().map_or(0, |h| h.score);
    hits.retain(|h| h.score * 3 >= top);
    hits.truncate(3);
    hits
}

/// 读取克隆里的 README。
pub fn readme(home: &Home, id: &str) -> String {
    let Ok(list) = fs::read_dir(home.clone_dir(id)) else {
        return String::new();
    };
    // 目录项顺序不固定，所以要排序：README.md 优先，其次是其他格式，最后是译文。
    let mut files: Vec<_> = list
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let rank = match name.strip_prefix("readme")? {
                ".md" => 0,
                "" | ".rst" | ".txt" | ".markdown" | ".adoc" | ".org" | ".mdx" => 1,
                _ => 2,
            };
            Some((rank, name, e.path()))
        })
        .collect();
    files.sort();
    files
        .first()
        .and_then(|f| fs::read(&f.2).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// 重新计算领域；手动指定过的保持不变。返回分类依据。
pub fn apply(home: &Home, e: &mut Entry) -> Result<Vec<Hit>> {
    if e.manual_domains {
        return Ok(vec![]);
    }
    let about = format!(
        "{} {}",
        e.full_name().replace(['/', '_'], " "),
        e.description
    );
    // 只看简介部分：后文常提到日志、命令行等，会造成误判。
    let intro: String = readme(home, &e.id).chars().take(800).collect();
    let hits = classify(&load(home)?, &e.topics, &about, &intro);
    e.domains = hits.iter().map(|h| h.id.clone()).collect();
    if e.domains.is_empty() {
        e.domains.push(NONE.into());
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rules() -> Vec<Domain> {
        serde_yaml_ng::from_str(include_str!("../assets/domains.yaml")).unwrap()
    }
    fn ids(topics: &[&str], about: &str, readme: &str) -> Vec<String> {
        let t: Vec<String> = topics.iter().map(|x| x.to_string()).collect();
        classify(&rules(), &t, about, readme)
            .into_iter()
            .map(|h| h.id)
            .collect()
    }
    #[test]
    fn whole_words() {
        assert!(has_word("A UI library", "ui"));
        assert!(!has_word("build tools", "ui"));
        assert!(has_word("一个数据库引擎", "数据库"));
    }
    #[test]
    fn uses_description_without_topics() {
        assert_eq!(
            ids(&[], "a barebones library for agents that think in code", ""),
            ["ai-agent"]
        );
    }
    #[test]
    fn primary_first_and_weak_dropped() {
        let r = ids(
            &["database", "cache", "key-value", "nosql", "message-broker"],
            "redis",
            "",
        );
        assert_eq!(r[0], "database");
        assert!(!r.contains(&"messaging-streaming".to_string()));
    }
    #[test]
    fn readme_only_as_fallback() {
        assert_eq!(ids(&[], "nothing here", "a compiler"), ["language-runtime"]);
        assert_eq!(ids(&["kubernetes"], "x", "a compiler"), ["cloud-infra"]);
        assert!(ids(&[], "x", "y").is_empty());
    }
}
