//! 提示可能同源的项目。只提示，不自动合并：是否同源要由人判断。
use crate::{
    domain,
    home::{Entry, Home, Record},
};

const WORDS: [&str; 14] = [
    "successor",
    "evolution",
    "replaced by",
    "superseded",
    "predecessor",
    "fork of",
    "forked from",
    "formerly",
    "rewrite of",
    "based on",
    "前身",
    "取代",
    "重写",
    "演进",
];

pub fn of(id: &str, records: &[Record]) -> String {
    records
        .iter()
        .find(|r| r.kind == "project" && r.id() == id)
        .map_or(id.into(), |r| r.str("lineage").into())
}

/// README 里有一行同时出现对方的地址和表示演变关系的词。
fn mentions(readme: &str, other: &str) -> bool {
    let url = format!("github.com/{}", other.to_lowercase());
    readme.to_lowercase().lines().any(|l| {
        let linked = l.match_indices(&url).any(|(i, m)| {
            !l[i + m.len()..]
                .starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        });
        linked && WORDS.iter().any(|w| l.contains(w))
    })
}

/// 返回 (项目, 项目, 理由)；谱系已经相同的不再提示。
pub fn hints(home: &Home, entries: &[Entry], records: &[Record]) -> Vec<(String, String, String)> {
    let readmes: Vec<String> = entries
        .iter()
        .map(|e| domain::readme(home, &e.id))
        .collect();
    let mut out = vec![];
    for (i, a) in entries.iter().enumerate() {
        for (j, b) in entries.iter().enumerate().skip(i + 1) {
            if of(&a.id, records) == of(&b.id, records) {
                continue;
            }
            let root = |e: &Entry| {
                e.source
                    .clone()
                    .unwrap_or(e.full_name().into())
                    .to_lowercase()
            };
            let owner = |e: &Entry| e.full_name().split('/').next().unwrap_or("").to_lowercase();
            let mut why = vec![];
            if root(a) == root(b) {
                why.push("GitHub 上是同一来源的 fork");
            }
            if mentions(&readmes[i], b.full_name()) || mentions(&readmes[j], a.full_name()) {
                why.push("README 提到两者的演变关系");
            }
            if owner(a) == owner(b) {
                why.push("属于同一组织");
            }
            if !why.is_empty() {
                out.push((a.id.clone(), b.id.clone(), why.join("、")));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::mentions;
    #[test]
    fn needs_link_and_wording() {
        let r = "Swarm is now replaced by the [SDK](https://github.com/OpenAI/sdk), a new thing.\nsee https://github.com/x/y";
        assert!(mentions(r, "openai/sdk"));
        assert!(!mentions(r, "openai/sd"));
        assert!(!mentions(r, "x/y"));
    }
}
