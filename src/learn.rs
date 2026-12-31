//! 学习卡片（Learn）板块：从每条知识记录的 `## Learn` 章节与核心字段提炼可落地学习要点，
//! 支持 CLI `uh learn`、MCP `uh_learn` 以及自动生成的 `knowledge/views/learn.md`。
use crate::{
    home::{Home, Record},
    stats,
};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::fmt::Write as _;

/// 供 TUI 阅读器使用的结构化条目。
#[derive(Clone, Debug)]
pub struct LearnItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub has_learn: bool,
    pub learn_text: String,
    pub full_text: String,
    pub search_haystack: String,
}

fn push_bullets_md(out: &mut String, heading: &str, v: &Value) {
    let items: Vec<&str> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if items.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n### {heading}");
    for i in items {
        let _ = writeln!(out, "- {i}");
    }
}

fn format_learn_markdown(c: &Value) -> String {
    let mut out = String::new();
    let kind = c["kind"].as_str().unwrap_or("");
    let title = c["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| c["id"].as_str().unwrap_or(""));
    let _ = writeln!(out, "# {title}  `[{kind}]` `{}`", c["id"].as_str().unwrap_or(""));

    if let Some(learn) = c["learn"].as_str() {
        let _ = writeln!(out, "\n## Learn\n\n{learn}");
    }
    match kind {
        "project" => {
            if !c["metaphor"].as_str().unwrap_or("").is_empty() {
                let _ = writeln!(out, "\n### Mental Model\n{}", c["metaphor"].as_str().unwrap_or(""));
            }
            push_bullets_md(&mut out, "Invariants", &c["invariants"]);
            push_bullets_md(&mut out, "Non-goals", &c["non_goals"]);
            push_bullets_md(&mut out, "Breakdowns / Pitfalls", &c["breakdowns"]);
            if let Some(decs) = c["decisions"].as_array() {
                if !decs.is_empty() {
                    let _ = writeln!(out, "\n### Related Decisions");
                    for d in decs {
                        let _ = writeln!(
                            out,
                            "- **{}** (`{}`): {}",
                            d["problem"].as_str().unwrap_or(""),
                            d["id"].as_str().unwrap_or(""),
                            d["summary"].as_str().unwrap_or("")
                        );
                    }
                }
            }
        }
        "decision" => {
            let s = c["summary"].as_str().unwrap_or("");
            if !s.is_empty() {
                let _ = writeln!(out, "\n### Summary\n{s}");
            }
            push_bullets_md(&mut out, "Benefits", &c["benefits"]);
            push_bullets_md(&mut out, "Costs", &c["costs"]);
            push_bullets_md(&mut out, "Limitations", &c["limitations"]);
        }
        "problem" => {
            let s = c["scenario"].as_str().unwrap_or("");
            if !s.is_empty() {
                let _ = writeln!(out, "\n### Scenario\n{s}");
            }
            push_bullets_md(&mut out, "Forces", &c["forces"]);
            let wh = c["why_hard"].as_str().unwrap_or("");
            if !wh.is_empty() {
                let _ = writeln!(out, "\n### Why Hard\n{wh}");
            }
            let b = c["boundary"].as_str().unwrap_or("");
            if !b.is_empty() {
                let _ = writeln!(out, "\n### Boundary\n{b}");
            }
        }
        _ => {
            let s = c["intent"].as_str().unwrap_or("");
            if !s.is_empty() {
                let _ = writeln!(out, "\n### Intent\n{s}");
            }
            push_bullets_md(&mut out, "Use When", &c["use_when"]);
            push_bullets_md(&mut out, "Avoid When", &c["avoid_when"]);
            push_bullets_md(&mut out, "Tradeoffs", &c["tradeoffs"]);
        }
    }
    out
}

pub fn load_items(home: &Home, domain: Option<&str>) -> Result<Vec<LearnItem>> {
    let entries = home.entries()?;
    let records = home.records()?;
    let in_domain = |r: &Record| -> bool {
        let Some(want) = domain else { return true };
        let by_proj = |id: &str| {
            entries
                .iter()
                .any(|e| e.id == id && e.domains.iter().any(|d| d == want))
        };
        match r.kind.as_str() {
            "project" => by_proj(r.id()),
            "decision" => by_proj(r.str("project")),
            _ => true,
        }
    };
    let rank = |k: &str| match k {
        "project" => 0,
        "problem" => 1,
        "decision" => 2,
        _ => 3,
    };
    let mut filtered: Vec<&Record> = records.iter().filter(|r| in_domain(r)).collect();
    filtered.sort_by(|a, b| rank(&a.kind).cmp(&rank(&b.kind)).then_with(|| a.id().cmp(b.id())));

    let mut out = Vec::with_capacity(filtered.len());
    for r in filtered {
        let c = record_card(r, &records);
        let title = if !r.str("name").is_empty() {
            r.str("name").to_string()
        } else {
            r.id().to_string()
        };
        let subtitle = ["metaphor", "summary", "scenario", "intent"]
            .iter()
            .map(|k| r.str(k))
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .to_string();
        let learn_text = format_learn_markdown(&c);
        let raw_file = std::fs::read_to_string(&r.path).unwrap_or_else(|_| r.body.clone());
        let full_text = format!("# {title}  `[{}]` `{}`\n\n{raw_file}", r.kind, r.id());
        let search_haystack = format!(
            "{} {} {} {} {}",
            r.kind, r.id(), title, subtitle, r.body
        )
        .to_lowercase();
        out.push(LearnItem {
            id: r.id().to_string(),
            kind: r.kind.clone(),
            title,
            has_learn: c["learn"].is_string(),
            learn_text,
            full_text,
            search_haystack,
        });
    }
    Ok(out)
}

/// 从 Markdown 正文中提取 `## Learn`（忽略大小写）章节内容。
pub fn extract_section(body: &str) -> Option<String> {
    let mut in_learn = false;
    let mut lines: Vec<&str> = vec![];
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("## ") {
            if in_learn {
                break;
            }
            if rest.trim().eq_ignore_ascii_case("learn") {
                in_learn = true;
            }
            continue;
        }
        if in_learn {
            lines.push(line);
        }
    }
    let content = lines.join("\n").trim().to_string();
    (!content.is_empty()).then_some(content)
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

fn record_card(r: &Record, records: &[Record]) -> Value {
    let learn_md = extract_section(&r.body);
    match r.kind.as_str() {
        "project" => {
            let related: Vec<Value> = records
                .iter()
                .filter(|d| d.kind == "decision" && d.str("project") == r.id())
                .map(|d| {
                    json!({
                        "id": d.id(),
                        "problem": d.str("problem"),
                        "summary": d.str("summary"),
                        "learn": extract_section(&d.body),
                    })
                })
                .collect();
            json!({
                "kind": "project",
                "id": r.id(),
                "name": r.str("name"),
                "depth": r.str("depth"),
                "metaphor": r.str("metaphor"),
                "invariants": r.data["invariants"].as_array().into_iter().flatten()
                    .filter_map(|i| i["rule"].as_str()).collect::<Vec<_>>(),
                "non_goals": str_list(&r.data["non_goals"]),
                "breakdowns": str_list(&r.data["breakdowns"]),
                "learn": learn_md,
                "decisions": related,
            })
        }
        "decision" => json!({
            "kind": "decision",
            "id": r.id(),
            "project": r.str("project"),
            "problem": r.str("problem"),
            "status": r.str("status"),
            "summary": r.str("summary"),
            "benefits": str_list(&r.data["benefits"]),
            "costs": str_list(&r.data["costs"]),
            "limitations": r.data["limitations"].as_array().into_iter().flatten()
                .map(|l| format!("{} -> {}", l["when"].as_str().unwrap_or(""), l["then"].as_str().unwrap_or("")))
                .collect::<Vec<_>>(),
            "learn": learn_md,
        }),
        "problem" => json!({
            "kind": "problem",
            "id": r.id(),
            "name": r.str("name"),
            "scenario": r.str("scenario"),
            "forces": str_list(&r.data["forces"]),
            "why_hard": r.str("why_hard"),
            "boundary": r.str("boundary"),
            "learn": learn_md,
        }),
        _ => json!({
            "kind": "pattern",
            "id": r.id(),
            "name": r.str("name"),
            "problem": r.str("problem"),
            "facet": r.str("facet"),
            "intent": r.str("intent"),
            "use_when": str_list(&r.data["use_when"]),
            "avoid_when": str_list(&r.data["avoid_when"]),
            "tradeoffs": str_list(&r.data["tradeoffs"]),
            "learn": learn_md,
        }),
    }
}

pub fn card(home: &Home, id: &str) -> Result<Value> {
    let records = home.records()?;
    let key = home
        .find(id)
        .map(|e| e.id)
        .unwrap_or_else(|_| id.to_string());
    let Some(r) = records.iter().find(|r| r.id() == key) else {
        if let Ok(e) = home.find(id) {
            bail!(
                "Project {} has not been analyzed yet (status: {}). Run `uh analyze {}` first.",
                e.id,
                stats::status(&e, &records),
                e.id
            );
        }
        bail!("Record not found: {id}. Run `uh search` to discover records.");
    };
    Ok(record_card(r, &records))
}

pub fn overview(home: &Home, domain: Option<&str>) -> Result<Value> {
    let entries = home.entries()?;
    let records = home.records()?;
    let projects: Vec<Value> = records
        .iter()
        .filter(|r| r.kind == "project")
        .filter(|r| {
            domain.is_none_or(|want| {
                entries
                    .iter()
                    .any(|e| e.id == r.id() && e.domains.iter().any(|d| d == want))
            })
        })
        .map(|r| {
            json!({
                "id": r.id(),
                "name": r.str("name"),
                "depth": r.str("depth"),
                "metaphor": r.str("metaphor"),
                "has_learn_section": extract_section(&r.body).is_some(),
                "learn": extract_section(&r.body),
            })
        })
        .collect();
    let problems: Vec<Value> = records
        .iter()
        .filter(|r| r.kind == "problem")
        .map(|r| {
            json!({
                "id": r.id(),
                "name": r.str("name"),
                "scenario": r.str("scenario"),
                "has_learn_section": extract_section(&r.body).is_some(),
            })
        })
        .collect();
    let patterns: Vec<Value> = records
        .iter()
        .filter(|r| r.kind == "pattern")
        .map(|r| {
            json!({
                "id": r.id(),
                "name": r.str("name"),
                "intent": r.str("intent"),
                "has_learn_section": extract_section(&r.body).is_some(),
            })
        })
        .collect();
    Ok(json!({
        "projects": projects,
        "problems": problems,
        "patterns": patterns,
    }))
}

fn print_bullets(title: &str, v: &Value) {
    let items: Vec<&str> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if items.is_empty() {
        return;
    }
    println!("\n### {title}");
    for i in items {
        println!("- {i}");
    }
}

pub fn print(home: &Home, id: Option<&str>, domain: Option<&str>, as_json: bool) -> Result<()> {
    if let Some(id) = id {
        let c = card(home, id)?;
        if as_json {
            println!("{}", serde_json::to_string_pretty(&c)?);
            return Ok(());
        }
        let kind = c["kind"].as_str().unwrap_or("");
        let title = c["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| c["id"].as_str().unwrap_or(""));
        println!("# Learn [{kind}]: {title} (`{}`)", c["id"].as_str().unwrap_or(""));
        if let Some(learn) = c["learn"].as_str() {
            println!("\n## Learn\n\n{learn}");
        }
        match kind {
            "project" => {
                if !c["metaphor"].as_str().unwrap_or("").is_empty() {
                    println!("\n### Mental Model\n{}", c["metaphor"].as_str().unwrap_or(""));
                }
                print_bullets("Invariants", &c["invariants"]);
                print_bullets("Non-goals", &c["non_goals"]);
                print_bullets("Breakdowns / Pitfalls", &c["breakdowns"]);
                if let Some(decs) = c["decisions"].as_array() {
                    if !decs.is_empty() {
                        println!("\n### Decisions");
                        for d in decs {
                            println!(
                                "- **{}** (`{}`): {}",
                                d["problem"].as_str().unwrap_or(""),
                                d["id"].as_str().unwrap_or(""),
                                d["summary"].as_str().unwrap_or("")
                            );
                        }
                    }
                }
            }
            "decision" => {
                println!("\n{}", c["summary"].as_str().unwrap_or(""));
                print_bullets("Benefits", &c["benefits"]);
                print_bullets("Costs", &c["costs"]);
                print_bullets("Limitations", &c["limitations"]);
            }
            "problem" => {
                println!("\n{}", c["scenario"].as_str().unwrap_or(""));
                print_bullets("Forces", &c["forces"]);
                if !c["why_hard"].as_str().unwrap_or("").is_empty() {
                    println!("\n### Why Hard\n{}", c["why_hard"].as_str().unwrap_or(""));
                }
            }
            _ => {
                println!("\n{}", c["intent"].as_str().unwrap_or(""));
                print_bullets("Use When", &c["use_when"]);
                print_bullets("Avoid When", &c["avoid_when"]);
                print_bullets("Tradeoffs", &c["tradeoffs"]);
            }
        }
        return Ok(());
    }

    let ov = overview(home, domain)?;
    if as_json {
        println!("{}", serde_json::to_string_pretty(&ov)?);
        return Ok(());
    }
    println!("# Learn Overview");
    if let Some(ps) = ov["projects"].as_array() {
        println!("\n## Projects ({})", ps.len());
        for p in ps {
            println!(
                "- **{}** (`{}`, depth={}): {}",
                p["name"].as_str().unwrap_or(""),
                p["id"].as_str().unwrap_or(""),
                p["depth"].as_str().unwrap_or(""),
                p["metaphor"].as_str().unwrap_or("")
            );
        }
    }
    if let Some(qs) = ov["problems"].as_array() {
        println!("\n## Problems ({})", qs.len());
        for q in qs {
            println!(
                "- **{}** (`{}`): {}",
                q["name"].as_str().unwrap_or(""),
                q["id"].as_str().unwrap_or(""),
                q["scenario"].as_str().unwrap_or("")
            );
        }
    }
    if let Some(pts) = ov["patterns"].as_array() {
        println!("\n## Patterns ({})", pts.len());
        for p in pts {
            println!(
                "- **{}** (`{}`): {}",
                p["name"].as_str().unwrap_or(""),
                p["id"].as_str().unwrap_or(""),
                p["intent"].as_str().unwrap_or("")
            );
        }
    }
    println!("\nTip: run `uh learn <id>` for a module's detailed Learn card.");
    Ok(())
}

/// 生成 `knowledge/views/learn.md` 视图。
pub fn render_view(records: &[Record]) -> String {
    let mut out = String::from(
        "# Learn Index\n\n> Generated by `uh rebuild`. Do not edit manually.\n",
    );
    for (kind, heading) in [
        ("project", "Projects"),
        ("problem", "Problems"),
        ("decision", "Decisions"),
        ("pattern", "Patterns"),
    ] {
        let items: Vec<&Record> = records.iter().filter(|r| r.kind == kind).collect();
        if items.is_empty() {
            continue;
        }
        out.push_str(&format!("\n## {heading}\n"));
        for r in items {
            let link = format!("../{kind}s/{}.md", r.id());
            let title = if !r.str("name").is_empty() {
                r.str("name")
            } else {
                r.id()
            };
            out.push_str(&format!("\n### [{title}]({link})\n\n"));
            if let Some(learn) = extract_section(&r.body) {
                out.push_str(&learn);
                out.push('\n');
            } else {
                let fallback = ["metaphor", "summary", "scenario", "intent"]
                    .iter()
                    .map(|k| r.str(k))
                    .find(|s| !s.is_empty())
                    .unwrap_or("");
                if !fallback.is_empty() {
                    out.push_str(fallback);
                    out.push('\n');
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn extracts_learn_section_case_insensitive() {
        let body = "## Overview\nhi\n\n## Learn\n- key point 1\n- key point 2\n\n## References\nfoo\n";
        assert_eq!(
            extract_section(body).as_deref(),
            Some("- key point 1\n- key point 2")
        );
        assert!(extract_section("## Overview\nno learn here").is_none());
    }

    #[test]
    fn render_view_prefers_learn_section_then_fallback() {
        let r1 = Record {
            kind: "project".into(),
            path: PathBuf::from("a.md"),
            data: json!({"id": "alpha", "name": "Alpha", "metaphor": "fallback metaphor"}),
            body: "## Learn\n- reusable takeaway\n".into(),
        };
        let r2 = Record {
            kind: "pattern".into(),
            path: PathBuf::from("b.md"),
            data: json!({"id": "beta", "name": "Beta", "intent": "do X cleanly"}),
            body: "no section".into(),
        };
        let md = render_view(&[r1, r2]);
        assert!(md.contains("- reusable takeaway"));
        assert!(md.contains("do X cleanly"));
        assert!(md.contains("../projects/alpha.md"));
        assert!(md.contains("../patterns/beta.md"));
    }
}
