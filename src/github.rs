//! GitHub 元数据与代码获取。只读取公开信息；设置 GITHUB_TOKEN 可提高额度。
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{env, fs, path::Path, process::Command, time::Duration};

/// 接受 `owner/repo`、https 地址（可带子路径）与 ssh 地址，返回 `owner/repo`。
pub fn parse(input: &str) -> Result<String> {
    let s = input.trim();
    let s = s
        .strip_prefix("git@github.com:")
        .or_else(|| s.strip_prefix("https://"))
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    let s = s.strip_prefix("github.com/").unwrap_or(s);
    let s = s.split(['?', '#']).next().unwrap_or("");
    let mut parts = s.split('/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let ok = |x: &str| {
        !x.is_empty()
            && !x.starts_with(['.', '-'])
            && x.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    // owner 里不会有点号；有点号说明这是别的网站的地址。
    if !ok(owner) || owner.contains('.') || !ok(repo) {
        bail!("不是 GitHub 项目地址：{input}（示例：owner/repo 或 https://github.com/owner/repo）");
    }
    Ok(format!("{owner}/{repo}"))
}

/// 由仓库名生成 slug。
pub fn slug(name: &str) -> String {
    let mapped: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    mapped
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn get(path: &str) -> Result<Value> {
    let base = env::var("UNDERS_GITHUB_API").unwrap_or("https://api.github.com".into());
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .build();
    let mut req = agent
        .get(&format!("{base}{path}"))
        .set("User-Agent", "underhoods-cli")
        .set("Accept", "application/vnd.github+json");
    if let Ok(t) = env::var("GITHUB_TOKEN") {
        if !t.is_empty() {
            req = req.set("Authorization", &format!("Bearer {t}"));
        }
    }
    match req.call() {
        Ok(r) => r.into_json().context("GitHub 返回了无法解析的内容"),
        Err(ureq::Error::Status(404, _)) => bail!("GitHub 上找不到该项目，或它是私有的"),
        Err(ureq::Error::Status(c @ (403 | 429), _)) => {
            bail!("GitHub 拒绝请求（{c}），通常是额度用完。设置 GITHUB_TOKEN 后重试")
        }
        Err(e) => Err(e).context("请求 GitHub 失败"),
    }
}

pub fn metadata(name: &str) -> Result<Value> {
    get(&format!("/repos/{name}"))
}

fn issue(i: &Value) -> Value {
    let body: String = i["body"].as_str().unwrap_or("").chars().take(800).collect();
    json!({"url": i["html_url"], "title": i["title"], "state": i["state"],
           "comments": i["comments"], "body": body})
}

/// 评论最多的 issue，用来寻找反证。取不到不影响分析。
pub fn issues(name: &str) -> Result<Vec<Value>> {
    let v = get(&format!(
        "/repos/{name}/issues?state=all&sort=comments&direction=desc&per_page=50"
    ))?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter(|i| i.get("pull_request").is_none())
        .map(issue)
        .collect())
}

/// 按编号取一个 issue 或 PR。
pub fn issue_by_number(name: &str, n: u64) -> Result<Value> {
    Ok(issue(&get(&format!("/repos/{name}/issues/{n}"))?))
}

/// 从链接里取 issue 或 PR 的编号，两者共用一套编号。
pub fn issue_number(url: &str) -> Option<u64> {
    let mut p = url
        .strip_prefix("https://github.com/")?
        .split(['/', '#', '?'])
        .skip(2);
    matches!(p.next()?, "issues" | "pull").then(|| p.next()?.parse().ok())?
}

/// 丢弃对代码目录的任何改动。
pub fn reset(dir: &Path) -> Result<()> {
    git(dir, &["checkout", "-q", "--force", "HEAD"])?;
    git(dir, &["clean", "-qfdx"])?;
    Ok(())
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        // 一分钟几乎没有数据就放弃，避免一直挂着。
        .env("GIT_HTTP_LOW_SPEED_LIMIT", "1000")
        .env("GIT_HTTP_LOW_SPEED_TIME", "60")
        .output()
        .context("无法运行 git")?;
    if !out.status.success() {
        bail!(
            "git {} 失败：{}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 把指定 commit（默认 HEAD）检出到 `dir`，返回完整 commit。
pub fn checkout(name: &str, dir: &Path, commit: Option<&str>) -> Result<String> {
    let base = env::var("UNDERS_GIT_BASE").unwrap_or("https://github.com".into());
    let url = format!("{base}/{name}");
    fs::create_dir_all(dir)?;
    if !dir.join(".git").exists() {
        git(dir, &["init", "-q"])?;
        // 不信任仓库里的符号链接：检出为普通文件，避免指向仓库之外。
        git(dir, &["config", "core.symlinks", "false"])?;
    }
    // 本地已有这个 commit 就不联网：仓库可能已删除、改为私有或被强制推送。
    let local =
        commit.filter(|c| git(dir, &["cat-file", "-e", &format!("{c}^{{commit}}")]).is_ok());
    if local.is_none() {
        let want = commit.unwrap_or("HEAD");
        git(dir, &["fetch", "-q", "--depth", "1", &url, want])?;
    }
    let target = local.unwrap_or("FETCH_HEAD");
    git(dir, &["checkout", "-q", "--force", "--detach", target])?;
    git(dir, &["clean", "-qfdx"])?;
    Ok(git(dir, &["rev-parse", "HEAD"])?.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::{issue_number, parse, slug};
    #[test]
    fn issue_numbers() {
        assert_eq!(
            issue_number("https://github.com/o/r/issues/12#issuecomment-3"),
            Some(12)
        );
        assert_eq!(issue_number("https://github.com/o/r/pull/7/files"), Some(7));
        assert_eq!(issue_number("https://github.com/o/r/commit/12"), None);
        assert_eq!(issue_number("https://github.com/o/r/issues/x"), None);
    }
    #[test]
    fn accepts_common_forms() {
        for s in [
            "o/r",
            "https://github.com/o/r",
            "http://www.github.com/o/r.git",
            "git@github.com:o/r.git",
            "github.com/o/r/tree/main/src",
            "https://github.com/o/r?tab=readme#x",
            " o/r/ ",
        ] {
            assert_eq!(parse(s).unwrap(), "o/r", "{s}");
        }
        assert_eq!(parse("vercel/next.js").unwrap(), "vercel/next.js");
    }
    #[test]
    fn rejects_others() {
        for s in [
            "",
            "r",
            "https://gitlab.com/o/r",
            "o/..",
            "../r",
            "-x/r",
            "o/r;rm",
            "https://github.com/o",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
    }
    #[test]
    fn slugs() {
        assert_eq!(slug("next.js"), "next-js");
        assert_eq!(slug("--A__b--"), "a-b");
    }
}
