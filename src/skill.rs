//! 跨 Agent Skill 分发：以 `~/.agents/skills/underhoods/SKILL.md` 为单一真实来源（SSOT），
//! 自动探测本机已安装的 agent 目录并建立软链（不支持时回退为复制）。
use crate::home::{write_atomic, Home};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

struct TargetSpec {
    name: &'static str,
    /// agent 根目录（相对 `$HOME`），用于探测是否已安装。
    detect_rel: &'static str,
    /// skill 文件路径（相对 `$HOME`）。
    skill_rel: &'static str,
}

const SSOT_REL: &str = ".agents/skills/underhoods/SKILL.md";

const TARGETS: [TargetSpec; 8] = [
    TargetSpec {
        name: "agents",
        detect_rel: ".agents",
        skill_rel: SSOT_REL,
    },
    TargetSpec {
        name: "claude",
        detect_rel: ".claude",
        skill_rel: ".claude/skills/underhoods/SKILL.md",
    },
    TargetSpec {
        name: "codex",
        detect_rel: ".codex",
        skill_rel: ".codex/skills/underhoods/SKILL.md",
    },
    TargetSpec {
        name: "cursor",
        detect_rel: ".cursor",
        skill_rel: ".cursor/skills/underhoods/SKILL.md",
    },
    TargetSpec {
        name: "gemini",
        detect_rel: ".gemini",
        skill_rel: ".gemini/skills/underhoods/SKILL.md",
    },
    TargetSpec {
        name: "opencode",
        detect_rel: ".config/opencode",
        skill_rel: ".config/opencode/skills/underhoods/SKILL.md",
    },
    TargetSpec {
        name: "windsurf",
        detect_rel: ".codeium/windsurf",
        skill_rel: ".codeium/windsurf/skills/underhoods/SKILL.md",
    },
    TargetSpec {
        name: "pi",
        detect_rel: ".pi",
        skill_rel: ".pi/agent/skills/underhoods/SKILL.md",
    },
];

#[derive(Serialize, Clone, Debug)]
pub struct InstallOutcome {
    pub target: String,
    pub path: PathBuf,
    pub mode: String, // "file" | "symlink"
}

#[derive(Serialize, Clone, Debug)]
pub struct SkillStatus {
    pub target: String,
    pub detected: bool,
    pub installed: bool,
    pub mode: String, // "file" | "symlink" | "missing"
    pub path: PathBuf,
}

fn user_home() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os("HOME").context("没有设置 HOME")?))
}

fn spec_by_name(name: &str) -> Option<&'static TargetSpec> {
    TARGETS.iter().find(|t| t.name == name)
}

pub fn render(home: &Home) -> Result<String> {
    let doc = fs::read_to_string(home.root.join("AGENTS.md"))
        .unwrap_or_else(|_| include_str!("../assets/AGENTS.md").to_string());
    let head = "---\nname: underhoods\ndescription: Query the local open-source design knowledge base (`uh` / `underhoods`). Use when making architecture or design decisions, comparing how open-source projects solve a problem, or collecting/analyzing GitHub repositories. 查询本地开源项目设计知识库，做架构决策、对比实现方案或分析 GitHub 项目时使用。\n---\n\n";
    Ok(format!("{head}Data directory: `{}`\n\n{doc}", home.root.display()))
}

fn link_or_copy(ssot: &Path, dst: &Path, content: &str) -> Result<String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    // 已存在时先移除（包括失效软链）。
    if let Ok(meta) = fs::symlink_metadata(dst) {
        if meta.file_type().is_dir() && !meta.file_type().is_symlink() {
            fs::remove_dir_all(dst)?;
        } else {
            fs::remove_file(dst)?;
        }
    }
    #[cfg(unix)]
    {
        if std::os::unix::fs::symlink(ssot, dst).is_ok() {
            return Ok("symlink".into());
        }
    }
    write_atomic(dst, content)?;
    Ok("file".into())
}

fn validate_targets(targets: &[String]) -> Result<()> {
    for t in targets {
        if t != "all" && spec_by_name(t).is_none() {
            let names: Vec<_> = TARGETS.iter().map(|x| x.name).collect();
            bail!("未知的 skill 目标：{t}。可选：all、{}", names.join("、"));
        }
    }
    Ok(())
}

/// 安装 skill。
/// - `targets` 与 `custom_dirs` 都为空：写 SSOT `~/.agents/skills/underhoods/SKILL.md`，并同步到本机探测到的 agent 目录。
/// - 指定 `targets`：按指定目标（支持 `all`）写入；若包含非 `agents` 目标，仍确保 SSOT 存在以便软链。
/// - 指定 `custom_dirs`：写入 `<dir>/underhoods/SKILL.md`（适合任意自定义 agent）。
pub fn install(
    home: &Home,
    targets: &[String],
    custom_dirs: &[PathBuf],
) -> Result<Vec<InstallOutcome>> {
    validate_targets(targets)?;
    let base = user_home()?;
    let ssot = base.join(SSOT_REL);
    let content = render(home)?;
    let mut outcomes = vec![];

    let auto_mode = targets.is_empty() && custom_dirs.is_empty();
    let want_all = targets.iter().any(|t| t == "all");
    let want_agents = auto_mode || want_all || targets.iter().any(|t| t == "agents");

    if want_agents || !targets.is_empty() {
        write_atomic(&ssot, &content)?;
        if want_agents {
            outcomes.push(InstallOutcome {
                target: "agents".into(),
                path: ssot.clone(),
                mode: "file".into(),
            });
        }
    }

    if auto_mode {
        for spec in TARGETS.iter().filter(|t| t.name != "agents") {
            if base.join(spec.detect_rel).is_dir() {
                let dst = base.join(spec.skill_rel);
                let mode = link_or_copy(&ssot, &dst, &content)?;
                outcomes.push(InstallOutcome {
                    target: spec.name.into(),
                    path: dst,
                    mode,
                });
            }
        }
    } else if want_all {
        for spec in TARGETS.iter().filter(|t| t.name != "agents") {
            let dst = base.join(spec.skill_rel);
            let mode = link_or_copy(&ssot, &dst, &content)?;
            outcomes.push(InstallOutcome {
                target: spec.name.into(),
                path: dst,
                mode,
            });
        }
    } else {
        for name in targets.iter().filter(|t| *t != "agents") {
            let spec = spec_by_name(name).expect("validated");
            let dst = base.join(spec.skill_rel);
            let mode = link_or_copy(&ssot, &dst, &content)?;
            outcomes.push(InstallOutcome {
                target: spec.name.into(),
                path: dst,
                mode,
            });
        }
    }

    for dir in custom_dirs {
        let dst = dir.join("underhoods/SKILL.md");
        write_atomic(&dst, &content)?;
        outcomes.push(InstallOutcome {
            target: format!("dir:{}", dir.display()),
            path: dst,
            mode: "file".into(),
        });
    }

    Ok(outcomes)
}

pub fn status() -> Result<Vec<SkillStatus>> {
    let base = user_home()?;
    let mut out = vec![];
    for spec in &TARGETS {
        let path = base.join(spec.skill_rel);
        let detected = spec.name == "agents" || base.join(spec.detect_rel).is_dir();
        let (installed, mode) = match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => (path.exists(), "symlink"),
            Ok(meta) if meta.file_type().is_file() => (true, "file"),
            _ => (false, "missing"),
        };
        out.push(SkillStatus {
            target: spec.name.into(),
            detected,
            installed,
            mode: mode.into(),
            path,
        });
    }
    Ok(out)
}

fn remove_skill_file(path: &Path) -> Result<bool> {
    let Ok(_) = fs::symlink_metadata(path) else {
        return Ok(false);
    };
    fs::remove_file(path)?;
    if let Some(dir) = path.parent() {
        if dir.file_name().is_some_and(|n| n == "underhoods")
            && fs::read_dir(dir).is_ok_and(|mut it| it.next().is_none())
        {
            let _ = fs::remove_dir(dir);
        }
    }
    Ok(true)
}

pub fn uninstall(targets: &[String], custom_dirs: &[PathBuf]) -> Result<Vec<PathBuf>> {
    validate_targets(targets)?;
    let base = user_home()?;
    let mut removed = vec![];

    let all_mode = (targets.is_empty() && custom_dirs.is_empty()) || targets.iter().any(|t| t == "all");
    if all_mode {
        for spec in &TARGETS {
            let p = base.join(spec.skill_rel);
            if remove_skill_file(&p)? {
                removed.push(p);
            }
        }
    } else {
        for name in targets {
            let spec = spec_by_name(name).expect("validated");
            let p = base.join(spec.skill_rel);
            if remove_skill_file(&p)? {
                removed.push(p);
            }
        }
    }

    for dir in custom_dirs {
        let p = dir.join("underhoods/SKILL.md");
        if remove_skill_file(&p)? {
            removed.push(p);
        }
    }

    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_known_targets() {
        assert!(validate_targets(&["claude".into(), "codex".into()]).is_ok());
        assert!(validate_targets(&["all".into()]).is_ok());
        assert!(validate_targets(&["unknown-agent".into()]).is_err());
    }

    #[test]
    fn link_or_copy_replaces_existing_symlink() {
        let tmp = env::temp_dir().join(format!("unders-skill-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let src = tmp.join("ssot.md");
        let dst = tmp.join("sub/SKILL.md");
        fs::write(&src, "v1").unwrap();
        let mode = link_or_copy(&src, &dst, "v1").unwrap();
        assert_eq!(mode, "symlink");
        assert_eq!(fs::read_to_string(&dst).unwrap(), "v1");
        let mode2 = link_or_copy(&src, &dst, "v1").unwrap();
        assert_eq!(mode2, "symlink");
        assert!(remove_skill_file(&dst).unwrap());
        let _ = fs::remove_dir_all(&tmp);
    }
}
