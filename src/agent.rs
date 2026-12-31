//! 调用外部 agent：多后端预设、超时、限流重试、用量记录。
use crate::home::{AgentConfig, Home};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, ExitStatus, Stdio},
    sync::{Mutex, Once},
    thread,
    time::{Duration, Instant},
};

/// 一次调用的用量。agent 没有报告时，token 与费用为空。
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cost: Option<f64>,
}

/// 提示词传入方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptVia {
    Stdin,
    Arg,
    File,
}

/// 解析 preset 之后的实际调用配置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedAgent {
    pub preset: String,
    pub command: String,
    pub args: Vec<String>,
    pub prompt_via: PromptVia,
    pub env_remove: Vec<String>,
}

pub const KNOWN_PRESETS: [&str; 5] = ["claude", "codex", "gemini", "opencode", "pi"];
pub const KNOWN_LEVELS: [&str; 4] = ["low", "medium", "high", "xhigh"];

/// 分析深度等级：影响问题数量、默认复核策略、提示词深度要求以及支持的 agent 推理参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Low,
    Medium,
    High,
    Xhigh,
}

impl Level {
    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "xhigh" => Ok(Self::Xhigh),
            other => bail!(
                "Unknown analysis level: {other}. Available: {}",
                KNOWN_LEVELS.join(", ")
            ),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
        }
    }
    pub fn max_problems(self) -> usize {
        match self {
            Self::Low => 1,
            Self::Medium => 3,
            Self::High => 5,
            Self::Xhigh => 8,
        }
    }
    pub fn default_review(self) -> bool {
        !matches!(self, Self::Low)
    }
    pub fn prompt_guidance(self) -> &'static str {
        match self {
            Self::Low => "快速概览（low）：depth 可标 partial；聚焦入口与主干决策，给出 1-2 条最关键的 code 证据即可，Learn 板块精炼总结 2-3 条核心要点。",
            Self::Medium => "标准分析（medium）：追踪关键调用路径并核对主要分支；每个结论附 code/doc 证据，记录主要代价与局限；Learn 板块写出可借鉴设计、常见陷阱与关键源码入口。",
            Self::High => "深度分析（high）：尽量追踪端到端主路径（满足条件时 depth 标 full），覆盖异常处理、边界条件与配置项；结合 issue 寻找反证；Learn 板块给出具体取舍、改造建议与动手验证练习。",
            Self::Xhigh => "极深分析（xhigh）：追求 depth: full，完整追踪主路径与关键子系统、并发/状态/恢复边界、测试与 issue 反证；每条决策尽量对比备选方案并给出最小实现骨架；Learn 板块需详细、可落地、可直接指导架构评审。",
        }
    }
}

fn preset_defaults(
    preset: &str,
) -> Option<(&'static str, Vec<&'static str>, &'static str, Vec<&'static str>)> {
    match preset {
        "claude" => Some((
            "claude",
            vec![
                "-p",
                "--output-format",
                "json",
                "--safe-mode",
                "--restricted",
                "--strict-mcp-config",
                "--no-session-persistence",
                "--permission-mode",
                "acceptEdits",
                "--tools",
                "Read,Glob,Grep,Write,Edit",
                "--add-dir",
                "{repo}",
            ],
            "--model",
            vec!["CLAUDECODE"],
        )),
        "codex" => Some((
            "codex",
            vec![
                "exec",
                "--json",
                "--sandbox",
                "workspace-write",
                "--add-dir",
                "{repo}",
                "-",
            ],
            "--model",
            vec![],
        )),
        "gemini" => Some((
            "gemini",
            vec![
                "-p",
                "",
                "--output-format",
                "json",
                "--approval-mode",
                "auto_edit",
                "--include-directories",
                "{repo}",
            ],
            "--model",
            vec![],
        )),
        "opencode" => Some((
            "opencode",
            vec!["run", "--format", "json"],
            "--model",
            vec![],
        )),
        "pi" => Some((
            "pi",
            vec![
                "--mode",
                "json",
                "--no-session",
                "--tools",
                "read,grep,find,ls,write,edit",
            ],
            "--model",
            vec![],
        )),
        _ => None,
    }
}

pub fn resolve(cfg: &AgentConfig) -> Result<ResolvedAgent> {
    let preset_name = cfg
        .preset
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (label, command, mut args, model_flag, mut env_remove) = match preset_name {
        None | Some("custom") => (
            preset_name.unwrap_or("custom").to_string(),
            cfg.command.clone(),
            cfg.args.clone(),
            Some("--model"),
            vec![],
        ),
        Some(name) => {
            let Some((def_cmd, def_args, mflag, def_env)) = preset_defaults(name) else {
                bail!(
                    "未知的 agent preset：{name}。可选：{}、custom",
                    KNOWN_PRESETS.join("、")
                );
            };
            let cmd = if cfg.command.trim().is_empty() {
                def_cmd.to_string()
            } else {
                cfg.command.clone()
            };
            let a = if cfg.args.is_empty() {
                def_args.into_iter().map(String::from).collect()
            } else {
                cfg.args.clone()
            };
            (
                name.to_string(),
                cmd,
                a,
                Some(mflag),
                def_env.into_iter().map(String::from).collect(),
            )
        }
    };

    if command.trim().is_empty() {
        bail!("agent 配置缺少 command 或有效的 preset");
    }

    // 兼容旧配置：直接写 command: claude 时也移除嵌套防重入变量。
    if label == "claude"
        || Path::new(&command)
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "claude")
    {
        if !env_remove.iter().any(|k| k == "CLAUDECODE") {
            env_remove.push("CLAUDECODE".into());
        }
    }
    for k in &cfg.env_remove {
        if !env_remove.iter().any(|existing| existing == k) {
            env_remove.push(k.clone());
        }
    }

    if let (Some(model), Some(flag)) = (cfg.model.as_deref().filter(|s| !s.is_empty()), model_flag)
    {
        // 如果 preset 有末尾的 `-`（如 codex stdin 占位符），把模型参数插在 `-` 前面。
        if args.last().is_some_and(|a| a == "-") {
            let pos = args.len() - 1;
            args.insert(pos, model.to_string());
            args.insert(pos, flag.to_string());
        } else {
            args.push(flag.to_string());
            args.push(model.to_string());
        }
    }

    if !cfg.extra_args.is_empty() {
        if args.last().is_some_and(|a| a == "-") {
            let pos = args.len() - 1;
            for (i, ea) in cfg.extra_args.iter().enumerate() {
                args.insert(pos + i, ea.clone());
            }
        } else {
            args.extend(cfg.extra_args.iter().cloned());
        }
    }

    let prompt_via = match cfg.prompt_via.as_deref().map(str::trim) {
        None | Some("") if label == "pi" => PromptVia::File,
        None | Some("") | Some("stdin") => PromptVia::Stdin,
        Some("arg") => PromptVia::Arg,
        Some("file") => PromptVia::File,
        Some(other) => bail!("无效的 prompt_via：{other}。可选：stdin、arg、file"),
    };

    if let Some(level_raw) = cfg.level.as_deref().filter(|s| !s.trim().is_empty()) {
        let lvl = Level::parse(level_raw)?;
        if cfg.args.is_empty() {
            match label.as_str() {
                "pi" => {
                    args.push("--thinking".into());
                    args.push(lvl.as_str().into());
                }
                "codex" => {
                    let pos = if args.last().is_some_and(|a| a == "-") {
                        args.len() - 1
                    } else {
                        args.len()
                    };
                    args.insert(pos, "-c".into());
                    args.insert(pos + 1, format!("model_reasoning_effort=\"{}\"", lvl.as_str()));
                }
                _ => {}
            }
        }
    }

    if label == "pi" && cfg.args.is_empty() {
        args.push("@prompt.md".into());
        args.push("请严格按照 prompt.md 中的说明完成任务。".into());
    }

    Ok(ResolvedAgent {
        preset: label,
        command,
        args,
        prompt_via,
        env_remove,
    })
}

/// 生成供 `config.yaml` 使用的预设片段。
pub fn preset_yaml(preset: &str) -> Result<String> {
    if !KNOWN_PRESETS.contains(&preset) {
        bail!(
            "Unknown preset: {preset}. Available: {}",
            KNOWN_PRESETS.join(", ")
        );
    }
    Ok(format!(
        "agent:\n  preset: {preset}\n  timeout_minutes: 60\n  retries: 2\n  retry_wait_seconds: 30\n"
    ))
}

#[derive(Default, Clone)]
struct AgentOverride {
    preset: Option<String>,
    model: Option<String>,
    level: Option<Level>,
}

static OVERRIDE: Mutex<AgentOverride> = Mutex::new(AgentOverride {
    preset: None,
    model: None,
    level: None,
});

/// 解析 preset 名（支持 `auto` 自动检测 PATH 中首个可用的内置 CLI）。
pub fn pick_preset(preset: &str) -> Result<String> {
    let p = preset.trim();
    if p == "auto" {
        let found = detect_available();
        let Some(first) = found.first() else {
            bail!(
                "No built-in agent CLI found in PATH ({})",
                KNOWN_PRESETS.join(", ")
            );
        };
        return Ok((*first).to_string());
    }
    if !KNOWN_PRESETS.contains(&p) {
        bail!(
            "Unknown agent preset: {p}. Available: auto, {}",
            KNOWN_PRESETS.join(", ")
        );
    }
    Ok(p.to_string())
}

/// 设置本次进程内的 agent / model / level 临时覆盖（优先于环境变量和 config.yaml）。
pub fn set_override(
    preset: Option<String>,
    model: Option<String>,
    level: Option<String>,
) -> Result<()> {
    let resolved_preset = match preset.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => Some(pick_preset(p)?),
        None => None,
    };
    let resolved_model = model.map(|m| m.trim().to_string()).filter(|m| !m.is_empty());
    let resolved_level = match level.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(l) => Some(Level::parse(l)?),
        None => None,
    };
    let mut g = OVERRIDE.lock().unwrap_or_else(|e| e.into_inner());
    g.preset = resolved_preset;
    g.model = resolved_model;
    g.level = resolved_level;
    Ok(())
}

/// 按优先级计算实际分析等级：CLI `--level` > `UH_LEVEL` > `config.yaml` > `medium`。
pub fn effective_level(home: &Home) -> Result<Level> {
    let ov = OVERRIDE.lock().unwrap_or_else(|e| e.into_inner()).level;
    if let Some(l) = ov {
        return Ok(l);
    }
    if let Ok(env_l) = env::var("UH_LEVEL") {
        if !env_l.trim().is_empty() {
            return Level::parse(&env_l);
        }
    }
    if let Some(cfg_l) = home.config()?.agent.level {
        if !cfg_l.trim().is_empty() {
            return Level::parse(&cfg_l);
        }
    }
    Ok(Level::Medium)
}

/// 按优先级计算实际使用的 agent 配置：CLI 参数 > 环境变量（UH_AGENT / UH_MODEL / UH_LEVEL）> config.yaml。
pub fn effective_config(home: &Home, role: &str) -> Result<AgentConfig> {
    let cfg = home.config()?;
    let base = match cfg.reviewer {
        Some(r) if role == "review" => r,
        _ => cfg.agent,
    };
    let ov = OVERRIDE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let env_preset = env::var("UH_AGENT").ok().filter(|s| !s.trim().is_empty());
    let env_model = env::var("UH_MODEL").ok().filter(|s| !s.trim().is_empty());
    let env_level = env::var("UH_LEVEL").ok().filter(|s| !s.trim().is_empty());
    let chosen_preset = ov.preset.or(env_preset);
    let chosen_model = ov.model.or(env_model);
    let chosen_level = match (ov.level, env_level) {
        (Some(l), _) => Some(l),
        (None, Some(s)) => Some(Level::parse(&s)?),
        (None, None) => None,
    };

    let mut out = if let Some(p) = chosen_preset {
        let p = pick_preset(&p)?;
        AgentConfig {
            preset: Some(p),
            command: String::new(),
            args: vec![],
            extra_args: vec![],
            model: None,
            prompt_via: None,
            level: base.level.clone(),
            env_remove: vec![],
            timeout_minutes: base.timeout_minutes,
            retries: base.retries,
            retry_wait_seconds: base.retry_wait_seconds,
        }
    } else {
        base
    };
    if let Some(m) = chosen_model {
        out.model = Some(m);
    }
    if let Some(l) = chosen_level {
        out.level = Some(l.as_str().to_string());
    }
    Ok(out)
}

fn backup_config(path: &Path) -> Result<()> {
    if path.is_file() {
        let bak = std::path::PathBuf::from(format!("{}.bak", path.display()));
        fs::copy(path, &bak).with_context(|| format!("Failed to backup {}", bak.display()))?;
    }
    Ok(())
}

fn preset_agent_config(
    preset: &str,
    model: Option<String>,
    level: Option<String>,
    base: &AgentConfig,
) -> Result<AgentConfig> {
    let p = pick_preset(preset)?;
    let lvl = match level {
        Some(s) if !s.trim().is_empty() => Some(Level::parse(&s)?.as_str().to_string()),
        _ => base.level.clone(),
    };
    Ok(AgentConfig {
        preset: Some(p),
        command: String::new(),
        args: vec![],
        extra_args: vec![],
        model: model.filter(|m| !m.trim().is_empty()),
        prompt_via: None,
        level: lvl,
        env_remove: vec![],
        timeout_minutes: base.timeout_minutes,
        retries: base.retries,
        retry_wait_seconds: base.retry_wait_seconds,
    })
}

/// 持久化更新默认分析后端（保留 reviewer 配置，自动备份原文件）。
pub fn set_default(
    home: &Home,
    preset: &str,
    model: Option<String>,
    level: Option<String>,
) -> Result<String> {
    let mut cfg = home.config()?;
    let next = preset_agent_config(preset, model, level, &cfg.agent)?;
    let chosen = next.preset.clone().unwrap_or_default();
    cfg.agent = next;
    let path = home.root.join("config.yaml");
    backup_config(&path)?;
    crate::home::write_atomic(&path, &serde_yaml_ng::to_string(&cfg)?)?;
    Ok(chosen)
}

/// 持久化更新默认分析等级（low | medium | high | xhigh），自动备份原文件。
pub fn set_level(home: &Home, level: &str) -> Result<Level> {
    let lvl = Level::parse(level)?;
    let mut cfg = home.config()?;
    cfg.agent.level = Some(lvl.as_str().to_string());
    let path = home.root.join("config.yaml");
    backup_config(&path)?;
    crate::home::write_atomic(&path, &serde_yaml_ng::to_string(&cfg)?)?;
    Ok(lvl)
}

/// 持久化更新或清除独立复核后端（保留 agent 配置，自动备份原文件）。
pub fn set_reviewer(
    home: &Home,
    preset: Option<&str>,
    model: Option<String>,
    clear: bool,
) -> Result<Option<String>> {
    let mut cfg = home.config()?;
    let chosen = if clear {
        cfg.reviewer = None;
        None
    } else {
        let p = preset.context("Missing reviewer preset")?;
        let next = preset_agent_config(p, model, None, &cfg.agent)?;
        let name = next.preset.clone();
        cfg.reviewer = Some(next);
        name
    };
    let path = home.root.join("config.yaml");
    backup_config(&path)?;
    crate::home::write_atomic(&path, &serde_yaml_ng::to_string(&cfg)?)?;
    Ok(chosen)
}

/// 检查命令是否可执行（支持绝对/相对路径和 PATH 查找）。
pub fn command_in_path(cmd: &str) -> bool {
    if cmd.trim().is_empty() {
        return false;
    }
    let p = Path::new(cmd);
    if cmd.contains('/') || p.is_absolute() {
        return is_executable(p);
    }
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| is_executable(&dir.join(cmd)))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// 检测 PATH 中可用的内置 agent CLI。
pub fn detect_available() -> Vec<&'static str> {
    KNOWN_PRESETS
        .into_iter()
        .filter(|cmd| command_in_path(cmd))
        .collect()
}

fn has(text: &str, words: &[&str]) -> bool {
    let t = text.to_lowercase();
    words.iter().any(|w| t.contains(w))
}

/// 额度用完时等待没有意义，与短暂限流分开处理。
fn out_of_quota(t: &str) -> bool {
    has(
        t,
        &[
            "usage limit",
            "session limit",
            "weekly limit",
            "hit your limit",
            "credit balance",
            "insufficient_quota",
            "quota exceeded",
            "exceeded your current quota",
            "billing hard limit",
        ],
    )
}
fn transient(t: &str) -> bool {
    has(
        t,
        &[
            "rate limit",
            "rate_limit",
            "ratelimit",
            "overloaded",
            "resource_exhausted",
            "too many requests",
            "error: 429",
            "error: 5",
            "status 429",
            "status 502",
            "status 503",
            "status 529",
            "connection error",
            "econnreset",
            "request timed out",
        ],
    )
}

/// 正在运行的 agent 所在的进程组。
static GROUPS: Mutex<Vec<i32>> = Mutex::new(vec![]);
static HANDLER: Once = Once::new();

fn signal(group: i32, sig: i32) {
    // SAFETY: 只发送信号；组已不存在时返回错误，可以忽略。
    unsafe {
        libc::kill(-group, sig);
    }
}

/// agent 在自己的进程组里，收不到终端的 Ctrl-C，由这里代为终止。
fn stop_agents_on_exit() {
    HANDLER.call_once(|| {
        let _ = ctrlc::set_handler(|| {
            // 拿着锁直到退出，防止又启动新的 agent。
            let groups = GROUPS.lock().unwrap_or_else(|e| e.into_inner());
            for g in groups.iter() {
                signal(*g, libc::SIGTERM);
            }
            if !groups.is_empty() {
                thread::sleep(Duration::from_millis(500));
            }
            for g in groups.iter() {
                signal(*g, libc::SIGKILL);
            }
            eprintln!("已中断。重跑同一命令会从断点继续");
            std::process::exit(130);
        });
    });
}

fn expand_args(
    resolved: &ResolvedAgent,
    work: &Path,
    repo: &Path,
    prompt: &str,
) -> Result<(Vec<String>, bool)> {
    let prompt_file = work.join("prompt.md");
    let uses_file = resolved.prompt_via == PromptVia::File
        || resolved.args.iter().any(|a| a.contains("{prompt_file}"));
    if uses_file {
        fs::write(&prompt_file, prompt)?;
    }
    let repo_s = repo.to_string_lossy();
    let work_s = work.to_string_lossy();
    let prompt_s = prompt_file.to_string_lossy();
    let mut args: Vec<String> = resolved
        .args
        .iter()
        .map(|a| {
            a.replace("{repo}", &repo_s)
                .replace("{work}", &work_s)
                .replace("{prompt_file}", &prompt_s)
        })
        .collect();
    if resolved.prompt_via == PromptVia::Arg {
        args.push(prompt.to_string());
    }
    let send_stdin = resolved.prompt_via == PromptVia::Stdin;
    Ok((args, send_stdin))
}

fn spawn(
    cfg: &AgentConfig,
    resolved: &ResolvedAgent,
    home: &Home,
    work: &Path,
    repo: &Path,
    prompt: &str,
) -> Result<Option<ExitStatus>> {
    stop_agents_on_exit();
    let (args, send_stdin) = expand_args(resolved, work, repo, prompt)?;
    let mut groups = GROUPS.lock().unwrap_or_else(|e| e.into_inner());
    let mut cmd = Command::new(&resolved.command);
    cmd.args(&args)
        .current_dir(work)
        // 单独成组，超时时才能连同它启动的进程一起终止。
        .process_group(0)
        .stdin(if send_stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(File::create(work.join("agent.out"))?)
        .stderr(File::create(work.join("agent.err"))?);
    for key in &resolved.env_remove {
        cmd.env_remove(key);
    }
    let mut child = cmd.spawn().with_context(|| {
        format!(
            "无法启动 {}。可在 {} 里更换",
            resolved.command,
            home.root.join("config.yaml").display()
        )
    })?;
    let group = child.id() as i32;
    groups.push(group);
    drop(groups);
    if send_stdin {
        // 另开线程写入：对方不读输入时也不会卡住超时检查。
        // 对方提前退出时写入会失败；真正的原因看退出码和日志。
        let mut stdin = child.stdin.take().context("无法写入提示词")?;
        let text = prompt.to_string();
        thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }
    let limit = Duration::from_secs(cfg.timeout_minutes * 60);
    let start = Instant::now();
    let result = loop {
        match child.try_wait() {
            Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(100)),
            Ok(Some(s)) => break Ok(Some(s)),
            other => {
                signal(group, libc::SIGTERM);
                for _ in 0..20 {
                    if !matches!(child.try_wait(), Ok(None)) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                signal(group, libc::SIGKILL);
                let _ = child.wait();
                break other;
            }
        }
    };
    GROUPS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|g| *g != group);
    Ok(result?)
}

/// 从 agent JSON/JSONL 输出中解析用量（兼容 Claude、Codex、Gemini 与通用 usage 字段）。
fn parse_usage(out: &str) -> (Usage, bool) {
    let values: Vec<Value> = if let Ok(v) = serde_json::from_str::<Value>(out.trim()) {
        vec![v]
    } else {
        out.lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .collect()
    };

    // 1. Claude JSONL: type == "result"
    if let Some(v) = values.iter().rev().find(|v| v["type"] == "result") {
        let u = &v["usage"];
        let input = u["input_tokens"].as_u64().map(|n| {
            n + u["cache_creation_input_tokens"].as_u64().unwrap_or(0)
                + u["cache_read_input_tokens"].as_u64().unwrap_or(0)
        });
        let usage = Usage {
            input,
            output: u["output_tokens"].as_u64(),
            cost: v["total_cost_usd"].as_f64(),
        };
        return (usage, v["is_error"] == true);
    }

    // 2. Codex JSONL: turn.completed / turn.failed / error
    let codex_err = values
        .iter()
        .any(|v| v["type"] == "turn.failed" || v["type"] == "error");
    let codex_turns: Vec<&Value> = values
        .iter()
        .filter(|v| v["type"] == "turn.completed" && v["usage"].is_object())
        .collect();
    if !codex_turns.is_empty() || codex_err {
        let mut inp = 0u64;
        let mut out_tok = 0u64;
        let mut has_any = false;
        for v in codex_turns {
            let u = &v["usage"];
            if let Some(n) = u["input_tokens"].as_u64() {
                has_any = true;
                inp += n + u["cached_input_tokens"].as_u64().unwrap_or(0);
            }
            if let Some(n) = u["output_tokens"].as_u64() {
                has_any = true;
                out_tok += n;
            }
        }
        return (
            Usage {
                input: has_any.then_some(inp),
                output: has_any.then_some(out_tok),
                cost: None,
            },
            codex_err,
        );
    }

    // 3. Gemini JSON: stats.models.*.tokens
    if let Some(v) = values.iter().rev().find(|v| v["stats"]["models"].is_object()) {
        let mut inp = 0u64;
        let mut out_tok = 0u64;
        let mut has_any = false;
        if let Some(models) = v["stats"]["models"].as_object() {
            for m in models.values() {
                let t = &m["tokens"];
                let p = t["prompt"].as_u64().or_else(|| t["input"].as_u64());
                let c = t["candidates"].as_u64().or_else(|| t["output"].as_u64());
                if let Some(n) = p {
                    has_any = true;
                    inp += n + t["cached"].as_u64().unwrap_or(0);
                }
                if let Some(n) = c {
                    has_any = true;
                    out_tok += n;
                }
            }
        }
        let is_err = !v["error"].is_null();
        return (
            Usage {
                input: has_any.then_some(inp),
                output: has_any.then_some(out_tok),
                cost: v["total_cost_usd"].as_f64(),
            },
            is_err,
        );
    }

    // 4. Pi JSONL: message_end (assistant) with message.usage
    let pi_msgs: Vec<&Value> = values
        .iter()
        .filter(|v| {
            v["type"] == "message_end"
                && v["message"]["role"] == "assistant"
                && v["message"]["usage"].is_object()
        })
        .collect();
    if !pi_msgs.is_empty() {
        let mut inp = 0u64;
        let mut out_tok = 0u64;
        let mut cost = 0.0f64;
        let mut has_tok = false;
        let mut has_cost = false;
        let mut is_err = false;
        for v in pi_msgs {
            let msg = &v["message"];
            let u = &msg["usage"];
            if let Some(n) = u["input"].as_u64() {
                has_tok = true;
                inp += n
                    + u["cacheRead"].as_u64().unwrap_or(0)
                    + u["cacheWrite"].as_u64().unwrap_or(0);
            }
            if let Some(n) = u["output"].as_u64() {
                has_tok = true;
                out_tok += n;
            }
            if let Some(c) = u["cost"]["total"].as_f64() {
                has_cost = true;
                cost += c;
            }
            if msg["stopReason"] == "error" || !msg["errorMessage"].is_null() {
                is_err = true;
            }
        }
        return (
            Usage {
                input: has_tok.then_some(inp),
                output: has_tok.then_some(out_tok),
                cost: has_cost.then_some(cost),
            },
            is_err,
        );
    }

    // 5. Generic fallback: any JSON line with usage.input_tokens / output_tokens
    if let Some(v) = values.iter().rev().find(|v| v["usage"].is_object()) {
        let u = &v["usage"];
        let input = u["input_tokens"].as_u64().map(|n| {
            n + u["cached_input_tokens"].as_u64().unwrap_or(0)
                + u["cache_read_input_tokens"].as_u64().unwrap_or(0)
                + u["cache_creation_input_tokens"].as_u64().unwrap_or(0)
        });
        let output = u["output_tokens"].as_u64();
        let cost = v["total_cost_usd"]
            .as_f64()
            .or_else(|| v["cost_usd"].as_f64());
        let is_err = v["is_error"] == true || (!v["error"].is_null());
        if input.is_some() || output.is_some() || cost.is_some() {
            return (Usage { input, output, cost }, is_err);
        }
    }

    (Usage::default(), false)
}

fn log(home: &Home, id: &str, role: &str, ok: bool, secs: u64, u: Usage) -> Result<()> {
    let line = json!({"time": chrono::Local::now().to_rfc3339(), "project": id, "role": role, "ok": ok,
        "seconds": secs, "input_tokens": u.input, "output_tokens": u.output, "cost_usd": u.cost});
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(home.root.join("usage.jsonl"))?;
    // 一次写完整行，多个任务同时追加也不会交错。
    f.write_all(format!("{line}\n").as_bytes())?;
    Ok(())
}

/// 运行一次 agent；遇到短暂故障会等待后重试。
pub fn call(
    home: &Home,
    id: &str,
    role: &str,
    work: &Path,
    repo: &Path,
    prompt: &str,
) -> Result<()> {
    let cfg = effective_config(home, role)?;
    let resolved = resolve(&cfg)?;
    let mut wait = cfg.retry_wait_seconds;
    for attempt in 0.. {
        let start = Instant::now();
        let status = spawn(&cfg, &resolved, home, work, repo, prompt)?;
        let read = |f: &str| {
            fs::read(work.join(f))
                .map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned())
        };
        let out = read("agent.out");
        let (usage, is_error) = parse_usage(&out);
        let ok = status.is_some_and(|s| s.success()) && !is_error;
        log(home, id, role, ok, start.elapsed().as_secs(), usage)?;
        if ok {
            return Ok(());
        }
        let Some(status) = status else {
            bail!("{} 超过 {} 分钟没有完成，已终止。重跑同一命令会从断点继续；时限在 config.yaml 的 timeout_minutes", resolved.command, cfg.timeout_minutes);
        };
        let text = format!("{out}\n{}", read("agent.err"));
        if out_of_quota(&text) {
            bail!(
                "额度已用完。恢复后重跑同一命令，会从断点继续\n{}",
                tail(&text)
            );
        }
        if !transient(&text) || attempt >= cfg.retries {
            bail!("{} 退出异常（{status}）：\n{}", resolved.command, tail(&text));
        }
        eprintln!(
            "[{id}] 遇到限流或网络故障，{wait} 秒后重试（{}/{}）",
            attempt + 1,
            cfg.retries
        );
        thread::sleep(Duration::from_secs(wait));
        wait *= 2;
    }
    unreachable!()
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let t = lines[lines.len().saturating_sub(8)..].join("\n");
    let skip = t.chars().count().saturating_sub(1500);
    t.chars().skip(skip).collect()
}

/// 按项目汇总用量。
pub fn report(home: &Home) -> Result<Vec<Value>> {
    let text = fs::read_to_string(home.root.join("usage.jsonl")).unwrap_or_default();
    let mut out: Vec<Value> = vec![];
    for l in text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let i = out.iter().position(|v| v["project"] == l["project"]).unwrap_or_else(|| {
            out.push(json!({"project": l["project"], "calls": 0, "failed": 0, "unreported": 0, "seconds": 0,
                "input_tokens": 0, "output_tokens": 0, "cost_usd": 0.0}));
            out.len() - 1
        });
        let v = &mut out[i];
        let mut bump = |k: &str, n: u64| v[k] = json!(v[k].as_u64().unwrap_or(0) + n);
        bump("calls", 1);
        bump("failed", u64::from(l["ok"] != true));
        bump("unreported", u64::from(l["cost_usd"].is_null()));
        for k in ["seconds", "input_tokens", "output_tokens"] {
            bump(k, l[k].as_u64().unwrap_or(0));
        }
        v["cost_usd"] =
            json!(v["cost_usd"].as_f64().unwrap_or(0.0) + l["cost_usd"].as_f64().unwrap_or(0.0));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_failures() {
        assert!(transient("API Error: 529 Overloaded"));
        assert!(transient("API Error: 503 unavailable"));
        assert!(transient("RESOURCE_EXHAUSTED: try again"));
        assert!(!transient("Invalid API key"));
        assert!(out_of_quota("You've hit your limit · resets 3pm"));
        assert!(out_of_quota("insufficient_quota: check billing"));
        assert!(!out_of_quota("rate limit exceeded"));
    }
    #[test]
    fn reads_usage_claude_codex_gemini_generic() {
        // Claude
        let (u, err) = parse_usage("noise\n{\"type\":\"result\",\"is_error\":false,\"total_cost_usd\":0.5,\"usage\":{\"input_tokens\":1,\"cache_read_input_tokens\":9,\"output_tokens\":3}}\n");
        assert_eq!(
            (u.input, u.output, u.cost, err),
            (Some(10), Some(3), Some(0.5), false)
        );
        // Codex
        let (u, err) = parse_usage(
            "{\"type\":\"thread.started\"}\n{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":10,\"cached_input_tokens\":5,\"output_tokens\":7}}\n",
        );
        assert_eq!(
            (u.input, u.output, u.cost, err),
            (Some(15), Some(7), None, false)
        );
        let (_, err) = parse_usage("{\"type\":\"turn.failed\",\"error\":{\"message\":\"boom\"}}\n");
        assert!(err);
        // Gemini
        let (u, err) = parse_usage(
            "{\"stats\":{\"models\":{\"gemini-2.5-pro\":{\"tokens\":{\"prompt\":20,\"cached\":4,\"candidates\":8}}}},\"error\":null}",
        );
        assert_eq!(
            (u.input, u.output, u.cost, err),
            (Some(24), Some(8), None, false)
        );
        // Pi
        let (u, err) = parse_usage(
            "{\"type\":\"session\",\"version\":3}\n{\"type\":\"message_end\",\"message\":{\"role\":\"assistant\",\"usage\":{\"input\":100,\"cacheRead\":25,\"cacheWrite\":5,\"output\":40,\"cost\":{\"total\":0.012}},\"stopReason\":\"stop\"}}\n{\"type\":\"message_end\",\"message\":{\"role\":\"assistant\",\"usage\":{\"input\":10,\"output\":5,\"cost\":{\"total\":0.003}},\"stopReason\":\"error\",\"errorMessage\":\"boom\"}}\n",
        );
        assert_eq!(u.input, Some(140));
        assert_eq!(u.output, Some(45));
        assert!((u.cost.unwrap() - 0.015).abs() < 1e-9);
        assert!(err);
        // Generic
        let (u, err) = parse_usage("{\"usage\":{\"input_tokens\":12,\"output_tokens\":4}}");
        assert_eq!(
            (u.input, u.output, u.cost, err),
            (Some(12), Some(4), None, false)
        );
        assert!(parse_usage("text").0.cost.is_none());
    }
    #[test]
    fn resolves_presets_and_legacy_config() {
        let base: AgentConfig = serde_yaml_ng::from_str("command: sh\nargs: ['a', '{repo}']\n").unwrap();
        let r = resolve(&base).unwrap();
        assert_eq!(r.command, "sh");
        assert_eq!(r.args, vec!["a", "{repo}"]);
        assert_eq!(r.prompt_via, PromptVia::Stdin);
        assert!(r.env_remove.is_empty());

        let codex: AgentConfig = serde_yaml_ng::from_str("preset: codex\nmodel: o3\nextra_args: ['--full-auto']\n").unwrap();
        let r = resolve(&codex).unwrap();
        assert_eq!(r.command, "codex");
        assert_eq!(r.args.last().map(String::as_str), Some("-"));
        assert!(r.args.windows(2).any(|w| w == ["--model", "o3"]));
        assert!(r.args.contains(&"--full-auto".to_string()));

        let gemini: AgentConfig = serde_yaml_ng::from_str("preset: gemini\nmodel: gemini-2.5-pro\n").unwrap();
        let r = resolve(&gemini).unwrap();
        assert_eq!(r.command, "gemini");
        assert!(r.args.windows(2).any(|w| w == ["--model", "gemini-2.5-pro"]));

        let claude: AgentConfig = serde_yaml_ng::from_str("command: /usr/bin/claude\nargs: ['-p']\n").unwrap();
        let r = resolve(&claude).unwrap();
        assert!(r.env_remove.contains(&"CLAUDECODE".to_string()));

        let pi: AgentConfig =
            serde_yaml_ng::from_str("preset: pi\nmodel: anthropic/claude-sonnet-4\n").unwrap();
        let r = resolve(&pi).unwrap();
        assert_eq!(r.command, "pi");
        assert_eq!(r.prompt_via, PromptVia::File);
        assert!(r
            .args
            .windows(2)
            .any(|w| w == ["--model", "anthropic/claude-sonnet-4"]));
        assert_eq!(r.args[r.args.len() - 2], "@prompt.md");

        let bad: AgentConfig = serde_yaml_ng::from_str("preset: unknown\n").unwrap();
        assert!(resolve(&bad).is_err());
    }

    #[test]
    fn set_default_and_reviewer_preserve_each_other() {
        let tmp = env::temp_dir().join(format!("uh-agent-cfg-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let home = Home { root: tmp.clone() };
        fs::write(tmp.join("config.yaml"), preset_yaml("claude").unwrap()).unwrap();

        let chosen = set_default(&home, "pi", Some("anthropic/claude-sonnet-4".into()), Some("high".into())).unwrap();
        assert_eq!(chosen, "pi");
        assert!(tmp.join("config.yaml.bak").is_file());
        assert_eq!(home.config().unwrap().agent.level.as_deref(), Some("high"));

        let lvl = set_level(&home, "xhigh").unwrap();
        assert_eq!(lvl, Level::Xhigh);
        assert_eq!(home.config().unwrap().agent.level.as_deref(), Some("xhigh"));

        let rev = set_reviewer(&home, Some("codex"), Some("o3".into()), false).unwrap();
        assert_eq!(rev.as_deref(), Some("codex"));
        let cfg = home.config().unwrap();
        assert_eq!(cfg.agent.preset.as_deref(), Some("pi"));
        assert_eq!(cfg.agent.model.as_deref(), Some("anthropic/claude-sonnet-4"));
        assert_eq!(cfg.reviewer.as_ref().unwrap().preset.as_deref(), Some("codex"));
        assert_eq!(cfg.reviewer.as_ref().unwrap().model.as_deref(), Some("o3"));

        let cleared = set_reviewer(&home, None, None, true).unwrap();
        assert!(cleared.is_none());
        let cfg2 = home.config().unwrap();
        assert_eq!(cfg2.agent.preset.as_deref(), Some("pi"));
        assert!(cfg2.reviewer.is_none());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn effective_config_applies_override_and_preserves_timeouts() {
        let tmp = env::temp_dir().join(format!("uh-agent-ov-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let home = Home { root: tmp.clone() };
        fs::write(
            tmp.join("config.yaml"),
            "agent:\n  preset: claude\n  timeout_minutes: 42\n  retries: 5\n  retry_wait_seconds: 9\n",
        )
        .unwrap();

        set_override(Some("pi".into()), Some("my-model".into()), Some("xhigh".into())).unwrap();
        let eff = effective_config(&home, "write").unwrap();
        assert_eq!(eff.preset.as_deref(), Some("pi"));
        assert_eq!(eff.model.as_deref(), Some("my-model"));
        assert_eq!(eff.level.as_deref(), Some("xhigh"));
        assert_eq!((eff.timeout_minutes, eff.retries, eff.retry_wait_seconds), (42, 5, 9));
        let r = resolve(&eff).unwrap();
        assert!(r.args.windows(2).any(|w| w == ["--thinking", "xhigh"]));
        set_override(None, None, None).unwrap();

        let codex: AgentConfig =
            serde_yaml_ng::from_str("preset: codex\nlevel: high\n").unwrap();
        let rc = resolve(&codex).unwrap();
        assert!(rc
            .args
            .windows(2)
            .any(|w| w == ["-c", "model_reasoning_effort=\"high\""]));
        assert!(Level::parse("invalid").is_err());
        assert_eq!(Level::Low.max_problems(), 1);
        assert!(!Level::Low.default_review());
        assert_eq!(Level::Xhigh.max_problems(), 8);

        let _ = fs::remove_dir_all(&tmp);
    }
}
