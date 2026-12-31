//! underhoods (uh)：收集、分类并分析 GitHub 项目的设计。
mod agent;
mod analyze;
mod check;
mod domain;
mod github;
mod home;
mod jobs;
mod learn;
mod lineage;
mod mcp;
mod pipeline;
mod review;
mod search;
mod setup;
mod skill;
mod stats;
mod synth;
mod tui;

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
enum AgentCmd {
    /// Set default analysis agent preset (auto, claude, codex, gemini, opencode, pi)
    Use {
        /// Preset name (or "auto" to pick first available CLI in PATH)
        preset: String,
        /// Optional default model name
        #[arg(long)]
        model: Option<String>,
        /// Optional default analysis level: low, medium, high, xhigh
        #[arg(long, short = 'l')]
        level: Option<String>,
    },
    /// Set default analysis depth level (low, medium, high, xhigh)
    Level {
        /// Analysis level: low, medium, high, xhigh
        level: String,
    },
    /// Set or clear an independent reviewer agent
    Reviewer {
        /// Reviewer preset name (auto, claude, codex, gemini, opencode, pi)
        #[arg(required_unless_present = "clear")]
        preset: Option<String>,
        /// Optional reviewer model name
        #[arg(long)]
        model: Option<String>,
        /// Clear independent reviewer and reuse the default agent
        #[arg(long, conflicts_with_all = ["preset", "model"])]
        clear: bool,
    },
}

#[derive(Subcommand)]
enum JobsCmd {
    /// Show logs for a background job
    Logs {
        /// Job id (or unique prefix)
        id: String,
        /// Number of trailing lines to show (0 for full log)
        #[arg(short = 'n', long, default_value_t = 50)]
        lines: usize,
        /// Follow log output until the job finishes
        #[arg(short, long)]
        follow: bool,
    },
    /// Stop a running background job
    Stop {
        /// Job id (or unique prefix)
        id: String,
    },
    /// Remove metadata and logs for finished jobs
    Clean,
}

#[derive(Subcommand)]
enum Cmd {
    /// Collect one or more GitHub repositories and classify them into domains
    Add {
        /// owner/repo or GitHub URL (one or more)
        #[arg(required = true)]
        repos: Vec<String>,
        /// Immediately analyze design after collecting
        #[arg(long)]
        analyze: bool,
        /// Run synthesis on affected problems after analysis
        #[arg(long, requires = "analyze")]
        synthesize: bool,
        /// Manually specify domains (comma-separated)
        #[arg(long, value_delimiter = ',')]
        domain: Vec<String>,
        /// Number of repositories to analyze concurrently
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
        /// Override agent preset for this run (or set UH_AGENT)
        #[arg(long, requires = "analyze")]
        agent: Option<String>,
        /// Override model for this run (or set UH_MODEL)
        #[arg(long, requires = "analyze")]
        model: Option<String>,
        /// Analysis depth level: low, medium, high, xhigh (or set UH_LEVEL)
        #[arg(long, short = 'l', requires = "analyze")]
        level: Option<String>,
        /// Run in background and return a job id immediately
        #[arg(long, short = 'b', requires = "analyze")]
        background: bool,
    },
    /// Analyze one or more projects with an agent, validate, and import into the knowledge base
    Analyze {
        #[arg(required_unless_present = "pending")]
        projects: Vec<String>,
        /// Analyze all unanalyzed or stale projects
        #[arg(long, conflicts_with = "projects")]
        pending: bool,
        /// With --pending, limit to a single domain
        #[arg(long, requires = "pending")]
        domain: Option<String>,
        /// Number of projects to analyze concurrently
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
        /// Problem id(s) to answer (repeatable; defaults to top domain problems)
        #[arg(long = "problem")]
        problems: Vec<String>,
        /// Run synthesis on affected problems after completion
        #[arg(long)]
        synthesize: bool,
        /// Skip independent review to save quota (records are marked unreviewed)
        #[arg(long)]
        no_review: bool,
        /// Ignore previous checkpoint and restart from scratch
        #[arg(long)]
        fresh: bool,
        /// Print prompts without running the agent
        #[arg(long)]
        dry_run: bool,
        /// Override agent preset for this run (or set UH_AGENT)
        #[arg(long)]
        agent: Option<String>,
        /// Override model for this run (or set UH_MODEL)
        #[arg(long)]
        model: Option<String>,
        /// Analysis depth level: low, medium, high, xhigh (or set UH_LEVEL)
        #[arg(long, short = 'l')]
        level: Option<String>,
        /// Run in background and return a job id immediately
        #[arg(long, short = 'b', conflicts_with = "dry_run")]
        background: bool,
    },
    /// Independently review existing analyses and revise flagged claims
    Review {
        #[arg(required_unless_present = "pending")]
        projects: Vec<String>,
        /// Review all projects with unreviewed decisions
        #[arg(long, conflicts_with = "projects")]
        pending: bool,
        /// Number of projects to review concurrently
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
        /// Ignore previous checkpoint and restart from scratch
        #[arg(long)]
        fresh: bool,
        /// Override agent preset for this run (or set UH_AGENT)
        #[arg(long)]
        agent: Option<String>,
        /// Override model for this run (or set UH_MODEL)
        #[arg(long)]
        model: Option<String>,
        /// Analysis depth level: low, medium, high, xhigh (or set UH_LEVEL)
        #[arg(long, short = 'l')]
        level: Option<String>,
        /// Run in background and return a job id immediately
        #[arg(long, short = 'b')]
        background: bool,
    },
    /// Synthesize across all decisions of a problem to merge duplicate patterns and update narrative
    Synthesize {
        /// Problem id(s) to synthesize
        #[arg(required_unless_present = "pending")]
        problems: Vec<String>,
        /// Synthesize all problems with new decisions since last run
        #[arg(long, conflicts_with = "problems")]
        pending: bool,
        /// Number of problems to synthesize concurrently
        #[arg(long, short, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=16))]
        jobs: u8,
        /// Skip independent review
        #[arg(long)]
        no_review: bool,
        /// Ignore previous checkpoint and restart from scratch
        #[arg(long)]
        fresh: bool,
        /// Override agent preset for this run (or set UH_AGENT)
        #[arg(long)]
        agent: Option<String>,
        /// Override model for this run (or set UH_MODEL)
        #[arg(long)]
        model: Option<String>,
        /// Analysis depth level: low, medium, high, xhigh (or set UH_LEVEL)
        #[arg(long, short = 'l')]
        level: Option<String>,
        /// Run in background and return a job id immediately
        #[arg(long, short = 'b')]
        background: bool,
    },
    /// Mark two projects as the same lineage (counted once for consensus)
    Lineage {
        project: String,
        /// Lineage id (usually the related project's id; use own id to mark independent)
        lineage: String,
    },
    /// Summarize agent calls, tokens, and estimated cost by project
    Usage {
        #[arg(long)]
        json: bool,
    },
    /// List collected projects
    List {
        #[arg(long)]
        domain: Option<String>,
        /// Filter by GitHub topic label
        #[arg(long)]
        label: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show a project or knowledge record
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Search records by space-separated keywords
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
    /// List domains and project counts
    Domains {
        #[arg(long)]
        json: bool,
    },
    /// Re-classify projects or assign domains manually
    Classify {
        project: Option<String>,
        /// Manually assign domains (comma-separated; first is primary)
        #[arg(long, value_delimiter = ',')]
        set: Vec<String>,
        /// Clear manual override and restore auto-classification
        #[arg(long, conflicts_with = "set")]
        auto: bool,
        /// Re-classify all projects
        #[arg(long, conflicts_with_all = ["project", "set", "auto"])]
        all: bool,
    },
    /// Update project metadata and code (marks existing analysis stale if commit changed)
    Update { project: String },
    /// Remove a project and its local clone (keeps knowledge records)
    Remove { project: String },
    /// Validate all knowledge records and code evidence
    Check {
        #[arg(long)]
        json: bool,
    },
    /// Recompute consensus, views, and index
    Rebuild,
    /// Initialize the data directory
    Init {
        /// Overwrite protocol, method, and templates with current version (keeps user data)
        #[arg(long)]
        refresh: bool,
    },
    /// Install cross-agent Skill (writes ~/.agents/skills/underhoods and symlinks detected agents)
    InstallSkill {
        /// Target agent(s) (repeatable or comma-separated): agents, claude, codex, cursor, gemini, opencode, windsurf, pi, all
        #[arg(long, value_delimiter = ',')]
        target: Vec<String>,
        /// Custom skills directory (repeatable); writes <dir>/underhoods/SKILL.md
        #[arg(long)]
        dir: Vec<PathBuf>,
        /// List detection and install status for all agents
        #[arg(long)]
        list: bool,
        /// Uninstall installed skills
        #[arg(long, conflicts_with = "list")]
        uninstall: bool,
    },
    /// Run read-only stdio MCP server, or print/install agent MCP configs
    Mcp {
        /// Print standard mcpServers JSON config snippet
        #[arg(long)]
        print_config: bool,
        /// Merge read-only MCP config into detected (or --target) agent configs
        #[arg(long, conflicts_with = "print_config")]
        install: bool,
        /// Target agent(s) for --install: claude, cursor, gemini, windsurf, codex, pi, all
        #[arg(long, value_delimiter = ',', requires = "install")]
        target: Vec<String>,
    },
    /// Initialize data directory and install cross-agent Skill (MCP is opt-in via --mcp)
    Setup {
        /// Also write read-only MCP config for detected agents
        #[arg(long)]
        mcp: bool,
        /// Configure analysis backend preset: auto, claude, codex, gemini, opencode, pi
        #[arg(long)]
        agent: Option<String>,
        /// With --agent, overwrite existing config.yaml even if preset differs
        #[arg(long, requires = "agent")]
        force_agent: bool,
    },
    /// Diagnose binary, data directory, Skill, MCP, and agent backend status
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Print self-discovery usage guide for AI agents
    Guide {
        #[arg(long)]
        json: bool,
    },
    /// View or switch the default analysis/review agent backend
    Agent {
        #[command(subcommand)]
        action: Option<AgentCmd>,
        #[arg(long)]
        json: bool,
    },
    /// Manage background analysis/review/synthesis jobs
    Jobs {
        #[command(subcommand)]
        action: Option<JobsCmd>,
        #[arg(long)]
        json: bool,
    },
    /// View Learn cards in an interactive terminal TUI (or plain/JSON output)
    Learn {
        /// Record id, owner/repo, or GitHub URL (omit for overview)
        id: Option<String>,
        /// Filter overview by domain
        #[arg(long)]
        domain: Option<String>,
        /// Disable interactive TUI and print plain Markdown/text
        #[arg(long)]
        plain: bool,
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    let code = match run(Cli::parse().cmd) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("错误：{e:#}");
            1
        }
    };
    jobs::record_exit(code);
    if code != 0 {
        std::process::exit(code);
    }
}

fn launch_background(home: &Home, label: &str) -> Result<()> {
    let job = jobs::spawn_background(home, label)?;
    println!(
        "Started background job {} (pid {})\nLog: {}\nFollow: uh jobs logs {} -f\nStop:   uh jobs stop {}",
        job.id,
        job.pid,
        job.log.display(),
        job.id,
        job.id
    );
    Ok(())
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
    println!("已收集过：{}{note}（用 uh update {} 更新）", e.id, e.id);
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
            "  没有匹配的规则。可以手动指定：uh classify {} --set <领域>",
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
                "这些问题有了新的决策，可以综合：uh synthesize {}",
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
            println!("提醒：{a} 与 {b} 可能同源（{why}），目前按两个独立样本计算。若确认同源：uh lineage {a} {}", lineage::of(&b, &records));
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
            agent,
            model,
            level,
            background,
        } => {
            agent::set_override(agent, model, level)?;
            let eff_level = agent::effective_level(&home)?;
            check_domains(&home, &domain)?;
            if background {
                let label = if repos.len() == 1 {
                    format!("add-{}", repos[0].rsplit('/').next().unwrap_or("repo"))
                } else {
                    "add".into()
                };
                return launch_background(&home, &label);
            }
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
                    review: eff_level.default_review(),
                    fresh: false,
                    jobs: jobs.into(),
                    level: eff_level,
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
                    println!("下一步：uh analyze {}", todo.join(" "));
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
            agent,
            model,
            level,
            background,
        } => {
            agent::set_override(agent, model, level)?;
            let eff_level = agent::effective_level(&home)?;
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
                if ids.is_empty() && !background {
                    println!("没有待分析的项目");
                    return Ok(());
                }
            }
            // 先确认全部存在，再开始花费额度。
            for p in &projects {
                push_unique(&mut ids, home.find(p)?.id);
            }
            if background {
                let label = if ids.len() == 1 {
                    format!("analyze-{}", ids[0])
                } else {
                    "analyze".into()
                };
                return launch_background(&home, &label);
            }
            if dry_run {
                for id in &ids {
                    println!("{}", analyze::preview(&home, id, &problems, eff_level)?);
                }
            } else {
                let opt = Options {
                    mode: Mode::Analyze,
                    problems,
                    review: !no_review && eff_level.default_review(),
                    fresh,
                    jobs: jobs.into(),
                    level: eff_level,
                };
                run_analysis(&home, &ids, &opt, synthesize)?;
            }
        }
        Cmd::Review {
            projects,
            pending,
            jobs,
            fresh,
            agent,
            model,
            level,
            background,
        } => {
            agent::set_override(agent, model, level)?;
            let eff_level = agent::effective_level(&home)?;
            let records = home.records()?;
            let mut ids = vec![];
            if pending {
                for e in home.entries()? {
                    let (done, all) = review::progress(&records, &e.id);
                    if done < all && stats::status(&e, &records) == "analyzed" {
                        ids.push(e.id);
                    }
                }
                if ids.is_empty() && !background {
                    println!("没有待复核的项目");
                    return Ok(());
                }
            }
            for p in &projects {
                push_unique(&mut ids, home.find(p)?.id);
            }
            if background {
                let label = if ids.len() == 1 {
                    format!("review-{}", ids[0])
                } else {
                    "review".into()
                };
                return launch_background(&home, &label);
            }
            let opt = Options {
                mode: Mode::Review,
                problems: vec![],
                review: true,
                fresh,
                jobs: jobs.into(),
                level: eff_level,
            };
            run_analysis(&home, &ids, &opt, false)?;
        }
        Cmd::Synthesize {
            problems,
            pending,
            jobs,
            no_review,
            fresh,
            agent,
            model,
            level,
            background,
        } => {
            agent::set_override(agent, model, level)?;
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
            if ids.is_empty() && !background {
                println!("没有待综合的问题");
                return Ok(());
            }
            if background {
                let label = if ids.len() == 1 {
                    format!("synth-{}", ids[0])
                } else {
                    "synth".into()
                };
                return launch_background(&home, &label);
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
                println!("已有分析针对旧版本。重新分析：uh analyze {}", e.id);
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
                println!("另有 {raw} 条决策没有独立复核，可执行 uh review --pending");
            }
            if !todo.is_empty() {
                println!(
                    "{} 个问题有未综合的决策，可执行 uh synthesize --pending",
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
                    println!("未探测到可自动配置的 agent 目录；可用 uh mcp --print-config 手动配置");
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
        Cmd::Agent { action, json } => match action {
            None => {
                let cfg = home.config()?;
                let eff = agent::effective_config(&home, "write")?;
                let eff_level = agent::effective_level(&home)?;
                let eff_res = agent::resolve(&eff).ok();
                let rev_res = cfg.reviewer.as_ref().and_then(|r| agent::resolve(r).ok());
                let available = agent::detect_available();
                let report = json!({
                    "agent": {
                        "preset": eff_res.as_ref().map(|r| r.preset.as_str()),
                        "command": eff_res.as_ref().map(|r| r.command.as_str()),
                        "model": eff.model,
                        "level": eff_level.as_str(),
                        "executable_found": eff_res.as_ref().is_some_and(|r| agent::command_in_path(&r.command)),
                    },
                    "reviewer": rev_res.as_ref().map(|r| json!({
                        "preset": r.preset,
                        "command": r.command,
                        "model": cfg.reviewer.as_ref().and_then(|c| c.model.as_deref()),
                        "executable_found": agent::command_in_path(&r.command),
                    })),
                    "available_in_path": available,
                    "presets": agent::KNOWN_PRESETS,
                    "levels": agent::KNOWN_LEVELS,
                });
                if json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    if let Some(r) = &eff_res {
                        let model_s = eff
                            .model
                            .as_deref()
                            .map(|m| format!(" (model: {m})"))
                            .unwrap_or_default();
                        let state = if agent::command_in_path(&r.command) {
                            "ok"
                        } else {
                            "not found in PATH"
                        };
                        println!(
                            "Default agent: {} -> {}{model_s} [level: {}] [{state}]",
                            r.preset,
                            r.command,
                            eff_level.as_str()
                        );
                    }
                    if let Some(r) = &rev_res {
                        let model_s = cfg
                            .reviewer
                            .as_ref()
                            .and_then(|c| c.model.as_deref())
                            .map(|m| format!(" (model: {m})"))
                            .unwrap_or_default();
                        let state = if agent::command_in_path(&r.command) {
                            "ok"
                        } else {
                            "not found in PATH"
                        };
                        println!("Reviewer:      {} -> {}{model_s} [{state}]", r.preset, r.command);
                    } else {
                        println!("Reviewer:      (same as default agent)");
                    }
                    println!(
                        "Detected CLIs: {}",
                        if available.is_empty() {
                            "none".into()
                        } else {
                            available.join(", ")
                        }
                    );
                    println!("Presets:       {}", agent::KNOWN_PRESETS.join(", "));
                    println!("Levels:        {}", agent::KNOWN_LEVELS.join(", "));
                }
            }
            Some(AgentCmd::Use {
                preset,
                model,
                level,
            }) => {
                let model_label = model.clone();
                let level_label = level.clone();
                let chosen = agent::set_default(&home, &preset, model, level)?;
                let m = model_label
                    .map(|s| format!(" (model: {s})"))
                    .unwrap_or_default();
                let l = level_label
                    .map(|s| format!(" [level: {s}]"))
                    .unwrap_or_default();
                println!("Default agent set to {chosen}{m}{l}");
            }
            Some(AgentCmd::Level { level }) => {
                let chosen = agent::set_level(&home, &level)?;
                println!("Default analysis level set to {}", chosen.as_str());
            }
            Some(AgentCmd::Reviewer {
                preset,
                model,
                clear,
            }) => {
                let model_label = model.clone();
                match agent::set_reviewer(&home, preset.as_deref(), model, clear)? {
                    Some(chosen) => {
                        let m = model_label
                            .map(|s| format!(" (model: {s})"))
                            .unwrap_or_default();
                        println!("Reviewer set to {chosen}{m}");
                    }
                    None => println!("Reviewer cleared (will reuse default agent)"),
                }
            }
        },
        Cmd::Jobs { action, json } => match action {
            None => {
                let list = jobs::list(&home)?;
                if json {
                    let out: Vec<Value> = list
                        .iter()
                        .map(|j| {
                            json!({
                                "id": j.id,
                                "pid": j.pid,
                                "status": jobs::job_status(j),
                                "args": j.args,
                                "started_at": j.started_at,
                                "finished_at": j.finished_at,
                                "exit_code": j.exit_code,
                                "log": j.log,
                            })
                        })
                        .collect();
                    println!("{}", serde_json::to_string_pretty(&out)?);
                } else if list.is_empty() {
                    println!("No background jobs");
                } else {
                    for j in &list {
                        println!(
                            "{:<8} pid {:<7} {:<36} uh {}",
                            jobs::job_status(j),
                            j.pid,
                            j.id,
                            j.args.join(" ")
                        );
                    }
                }
            }
            Some(JobsCmd::Logs { id, lines, follow }) => {
                jobs::logs(&home, &id, lines, follow)?;
            }
            Some(JobsCmd::Stop { id }) => {
                jobs::stop(&home, &id)?;
            }
            Some(JobsCmd::Clean) => {
                let n = jobs::clean(&home)?;
                println!("Removed {n} finished job(s)");
            }
        },
        Cmd::Learn {
            id,
            domain,
            plain,
            json,
        } => {
            if json || plain || !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
                learn::print(&home, id.as_deref(), domain.as_deref(), json)?;
            } else {
                tui::run(&home, id.as_deref(), domain.as_deref())?;
            }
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
        bail!("没有找到 {id}。可以用 uh search 查找");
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
        bail!("没有找到 {id}。可以用 uh search 查找");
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
