//! 系统接入与自发现：`setup`、`doctor`、`guide`。
use crate::{
    agent,
    home::{write_atomic, Home},
    mcp, skill, stats,
};
use anyhow::Result;
use serde_json::{json, Value};
use std::{env, fs, path::PathBuf};

pub fn guide_data(home: &Home) -> Result<Value> {
    let agents_md = fs::read_to_string(home.root.join("AGENTS.md"))
        .unwrap_or_else(|_| include_str!("../assets/AGENTS.md").to_string());
    Ok(json!({
        "name": "underhoods",
        "bin": "uh",
        "aliases": ["underhoods"],
        "version": env!("CARGO_PKG_VERSION"),
        "home": home.root,
        "index": home.root.join("index.json"),
        "views_dir": home.knowledge().join("views"),
        "mcp": {
            "command": "uh mcp",
            "mode": "read-only",
            "print_config": "uh mcp --print-config",
            "install": "uh mcp --install"
        },
        "commands": [
            {"cmd": "uh search <query> --json", "purpose": "Search problems, patterns, decisions, or projects by keyword"},
            {"cmd": "uh show <id> --json", "purpose": "Show a full record and related decisions"},
            {"cmd": "uh list [--domain <d>] [--label <l>] --json", "purpose": "List collected projects with analysis and review status"},
            {"cmd": "uh domains --json", "purpose": "List all domains and project counts"},
            {"cmd": "uh learn [id] [--domain <d>] --json", "purpose": "Show Learn cards or overview across modules"},
            {"cmd": "uh check --json", "purpose": "Validate knowledge records, evidence, and pending review/synthesis"},
            {"cmd": "uh doctor --json", "purpose": "Diagnose binary, data dir, Skill, MCP, and agent backend status"}
        ],
        "guide": agents_md
    }))
}

pub fn print_guide(home: &Home, as_json: bool) -> Result<()> {
    let data = guide_data(home)?;
    if as_json {
        println!("{}", serde_json::to_string_pretty(&data)?);
    } else {
        println!("数据目录：{}\n", home.root.display());
        println!("{}", data["guide"].as_str().unwrap_or(""));
    }
    Ok(())
}

fn exe_in_path() -> (Option<PathBuf>, bool) {
    let exe = env::current_exe().ok();
    let in_path = env::var_os("PATH")
        .map(|paths| {
            env::split_paths(&paths).any(|dir| {
                let candidate = dir.join("uh");
                candidate.is_file()
            })
        })
        .unwrap_or(false);
    (exe, in_path)
}

pub fn run_setup(
    home: &Home,
    install_mcp: bool,
    agent_opt: Option<&str>,
    force_agent: bool,
) -> Result<()> {
    {
        let _lock = home.lock()?;
        home.init(false)?;
        stats::rebuild(home)?;
    }
    println!("数据目录：{}", home.root.display());

    // 默认安装跨 Agent Skill（SSOT + 自动探测软链）。
    let outcomes = skill::install(home, &[], &[])?;
    for o in &outcomes {
        println!(
            "已安装 Skill [{}]（{}）：{}",
            o.target,
            o.mode,
            o.path.display()
        );
    }

    // MCP 仅在显式要求时写入各 agent 配置。
    if install_mcp {
        let updated = mcp::install_config(home, &[])?;
        if updated.is_empty() {
            println!("未探测到支持自动配置 MCP 的 agent 目录；可用 uh mcp --print-config 手动配置");
        } else {
            for p in updated {
                println!("已写入 MCP 配置：{}", p.display());
            }
        }
    }

    if let Some(choice) = agent_opt {
        let preset = if choice == "auto" {
            let found = agent::detect_available();
            match found.first() {
                Some(p) => (*p).to_string(),
                None => {
                    println!("PATH 中未检测到内置 agent CLI（claude/codex/gemini/opencode/pi），跳过 config.yaml 修改");
                    return Ok(());
                }
            }
        } else {
            choice.to_string()
        };
        let snippet = agent::preset_yaml(&preset)?;
        let cfg_path = home.root.join("config.yaml");
        let existing_preset = home
            .config()
            .ok()
            .and_then(|c| c.agent.preset)
            .unwrap_or_default();
        if !force_agent && cfg_path.exists() && !existing_preset.is_empty() && existing_preset != preset {
            println!(
                "已存在 config.yaml（当前 preset：{existing_preset}），如需切换为 {preset} 请加 --force-agent"
            );
        } else {
            if cfg_path.exists() {
                let bak = PathBuf::from(format!("{}.bak", cfg_path.display()));
                fs::copy(&cfg_path, &bak)?;
            }
            write_atomic(&cfg_path, &snippet)?;
            println!("已将分析后端配置为 preset: {preset}（{}）", cfg_path.display());
        }
    }

    let (_, in_path) = exe_in_path();
    if !in_path {
        println!("提示：当前 PATH 中未找到 uh，请将安装目录的 bin 加入 PATH");
    }
    if !install_mcp {
        println!("提示：MCP 默认不自动写入配置；如需为 agent 启用只读 MCP，运行 uh mcp --install");
    }
    Ok(())
}

pub fn run_doctor(home: &Home, as_json: bool) -> Result<()> {
    let (exe, in_path) = exe_in_path();
    let cfg = home.config()?;
    let agent_res = agent::resolve(&cfg.agent).ok();
    let agent_ok = agent_res
        .as_ref()
        .is_some_and(|r| agent::command_in_path(&r.command));
    let reviewer_res = cfg.reviewer.as_ref().and_then(|r| agent::resolve(r).ok());
    let reviewer_ok = reviewer_res
        .as_ref()
        .map(|r| agent::command_in_path(&r.command));
    let available_agents = agent::detect_available();
    let skills = skill::status()?;
    let mcps = mcp::status()?;
    let home_ok = home.root.join("config.yaml").is_file()
        && home.root.join("index.json").is_file()
        && home.root.join("AGENTS.md").is_file();

    let report = json!({
        "executable": exe,
        "in_path": in_path,
        "home": {
            "path": home.root,
            "ok": home_ok,
        },
        "available_agent_clis": available_agents,
        "configured_agent": {
            "preset": agent_res.as_ref().map(|r| r.preset.as_str()),
            "command": agent_res.as_ref().map(|r| r.command.as_str()),
            "executable_found": agent_ok,
        },
        "configured_reviewer": reviewer_res.as_ref().map(|r| json!({
            "preset": r.preset,
            "command": r.command,
            "executable_found": reviewer_ok.unwrap_or(false),
        })),
        "skills": skills,
        "mcp": mcps,
    });

    if as_json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!(
        "二进制：{}\nPATH 可见：{}",
        exe.as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "未知".into()),
        if in_path { "是" } else { "否" }
    );
    println!(
        "数据目录：{}（{}）",
        home.root.display(),
        if home_ok { "正常" } else { "缺少文件" }
    );
    println!(
        "PATH 中可用的 agent CLI：{}",
        if available_agents.is_empty() {
            "无".into()
        } else {
            available_agents.join("、")
        }
    );
    if let Some(r) = &agent_res {
        println!(
            "当前分析后端：preset={} command={}（{}）",
            r.preset,
            r.command,
            if agent_ok { "可执行" } else { "未找到" }
        );
    }
    if let Some(r) = &reviewer_res {
        println!(
            "当前复核后端：preset={} command={}（{}）",
            r.preset,
            r.command,
            if reviewer_ok == Some(true) {
                "可执行"
            } else {
                "未找到"
            }
        );
    }
    println!("\nSkill 状态：");
    for s in &skills {
        let state = if s.installed {
            format!("已安装（{}）", s.mode)
        } else if s.detected {
            "未安装（已探测到目录）".into()
        } else {
            "未安装".into()
        };
        println!("  {:<10} {:<24} {}", s.target, state, s.path.display());
    }
    println!("\nMCP 状态（按需单独配置）：");
    for m in &mcps {
        let state = if m.configured {
            "已配置"
        } else if m.detected {
            "未配置（已探测到目录）"
        } else {
            "未配置"
        };
        println!("  {:<10} {:<24} {}", m.target, state, m.path.display());
    }
    Ok(())
}
