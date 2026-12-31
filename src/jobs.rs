//! 后台任务管理：使用 detached 进程执行 `analyze` / `review` / `synthesize` / `add --analyze`，
//! 并将元数据和日志保存在 `<home>/jobs/`。
use crate::home::{write_atomic, Home};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct JobRecord {
    pub id: String,
    pub pid: u32,
    pub args: Vec<String>,
    pub started_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    pub log: PathBuf,
}

fn jobs_dir(home: &Home) -> PathBuf {
    home.root.join("jobs")
}

fn meta_path(home: &Home, id: &str) -> PathBuf {
    jobs_dir(home).join(format!("{id}.json"))
}

fn sanitize_label(label: &str) -> String {
    let mut s = String::new();
    for ch in label.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            s.push(ch.to_ascii_lowercase());
        } else {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "job".into()
    } else {
        s.chars().take(32).collect()
    }
}

/// 剥离 `-b` / `--background` 标志，保留其余全部参数（含 `--agent`、`--model` 等）。
pub fn strip_bg_args(args: Vec<OsString>) -> Vec<OsString> {
    let mut out = vec![];
    for a in args {
        if a == "--background" || a == "-b" {
            continue;
        }
        out.push(a);
    }
    out
}

pub fn save(home: &Home, job: &JobRecord) -> Result<()> {
    write_atomic(&meta_path(home, &job.id), &serde_json::to_string_pretty(job)?)
}

pub fn spawn_background(home: &Home, label: &str) -> Result<JobRecord> {
    let dir = jobs_dir(home);
    fs::create_dir_all(&dir)?;

    let raw_args: Vec<OsString> = env::args_os().skip(1).collect();
    let child_args = strip_bg_args(raw_args);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let id = format!("{}-{stamp}-{}", sanitize_label(label), std::process::id());
    let log_path = dir.join(format!("{id}.log"));

    let log_out = File::create(&log_path)
        .with_context(|| format!("Failed to create log file: {}", log_path.display()))?;
    let log_err = log_out.try_clone()?;

    let exe = env::current_exe().context("Failed to locate current executable")?;
    let mut cmd = Command::new(exe);
    cmd.args(&child_args)
        .env("UH_JOB_ID", &id)
        .stdin(Stdio::null())
        .stdout(log_out)
        .stderr(log_err);

    // SAFETY: setsid() is async-signal-safe and detaches the child into its own session.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    let child = cmd.spawn().context("Failed to spawn background job")?;
    let pid = child.id();
    let record = JobRecord {
        id,
        pid,
        args: child_args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect(),
        started_at: chrono::Local::now().to_rfc3339(),
        finished_at: None,
        exit_code: None,
        log: log_path,
    };
    save(home, &record)?;
    Ok(record)
}

/// 当进程由 `spawn_background` 启动时，退出前记录结束时间与退出码。
pub fn record_exit(exit_code: i32) {
    let Ok(id) = env::var("UH_JOB_ID") else {
        return;
    };
    if id.trim().is_empty() {
        return;
    }
    let Ok(home) = Home::open() else {
        return;
    };
    let path = meta_path(&home, &id);
    let Ok(text) = fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut job) = serde_json::from_str::<JobRecord>(&text) else {
        return;
    };
    job.finished_at = Some(chrono::Local::now().to_rfc3339());
    job.exit_code = Some(exit_code);
    let _ = save(&home, &job);
}

pub fn is_alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks whether the process exists.
    let rc = unsafe { libc::kill(pid as i32, 0) };
    if rc == 0 {
        return true;
    }
    io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

pub fn job_status(job: &JobRecord) -> &'static str {
    match job.exit_code {
        Some(0) => "done",
        Some(_) => "failed",
        None if is_alive(job.pid) => "running",
        None => "stopped",
    }
}

pub fn list(home: &Home) -> Result<Vec<JobRecord>> {
    let dir = jobs_dir(home);
    if !dir.is_dir() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "json") {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(job) = serde_json::from_str::<JobRecord>(&text) {
                    out.push(job);
                }
            }
        }
    }
    out.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(out)
}

pub fn find(home: &Home, id: &str) -> Result<JobRecord> {
    let all = list(home)?;
    if let Some(j) = all.iter().find(|j| j.id == id) {
        return Ok(j.clone());
    }
    let matches: Vec<_> = all.iter().filter(|j| j.id.starts_with(id)).collect();
    match matches.as_slice() {
        [only] => Ok((*only).clone()),
        [] => bail!("Job not found: {id}. Run `uh jobs` to list jobs."),
        _ => bail!("Ambiguous job prefix: {id} ({} matches)", matches.len()),
    }
}

pub fn logs(home: &Home, id: &str, lines: usize, follow: bool) -> Result<()> {
    let job = find(home, id)?;
    if !job.log.exists() {
        bail!("Log file not found: {}", job.log.display());
    }
    let text = fs::read_to_string(&job.log)?;
    let mut offset = text.len() as u64;
    if lines == 0 {
        print!("{text}");
    } else {
        let all: Vec<&str> = text.lines().collect();
        let start = all.len().saturating_sub(lines);
        for line in &all[start..] {
            println!("{line}");
        }
    }
    io::stdout().flush()?;

    if !follow {
        return Ok(());
    }

    let mut buf = Vec::new();
    loop {
        let current = find(home, &job.id).unwrap_or_else(|_| job.clone());
        let running = job_status(&current) == "running";
        if let Ok(mut f) = File::open(&job.log) {
            if f.seek(SeekFrom::Start(offset)).is_ok() {
                buf.clear();
                if let Ok(n) = f.read_to_end(&mut buf) {
                    if n > 0 {
                        offset += n as u64;
                        let _ = io::stdout().write_all(&buf);
                        let _ = io::stdout().flush();
                    }
                }
            }
        }
        if !running {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

pub fn stop(home: &Home, id: &str) -> Result<()> {
    let mut job = find(home, id)?;
    if job_status(&job) != "running" {
        println!("Job {} is not running (status: {})", job.id, job_status(&job));
        return Ok(());
    }
    let pid = job.pid as i32;
    // SAFETY: target the detached session/process group first, then the direct pid.
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
        libc::kill(pid, libc::SIGTERM);
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while is_alive(job.pid) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
    }
    if is_alive(job.pid) {
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
            libc::kill(pid, libc::SIGKILL);
        }
    }
    job.finished_at = Some(chrono::Local::now().to_rfc3339());
    job.exit_code = Some(143);
    save(home, &job)?;
    println!("Stopped job {} (pid {})", job.id, job.pid);
    Ok(())
}

pub fn clean(home: &Home) -> Result<usize> {
    let mut removed = 0;
    for job in list(home)? {
        if job_status(&job) == "running" {
            continue;
        }
        let _ = fs::remove_file(meta_path(home, &job.id));
        let _ = fs::remove_file(&job.log);
        removed += 1;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_background_flags_only() {
        let args = vec!["analyze", "noodle", "-b", "--agent", "pi", "--background", "--model", "m"]
            .into_iter()
            .map(OsString::from)
            .collect();
        let stripped: Vec<String> = strip_bg_args(args)
            .into_iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert_eq!(stripped, vec!["analyze", "noodle", "--agent", "pi", "--model", "m"]);
    }

    #[test]
    fn classifies_job_status() {
        let mk = |exit_code| JobRecord {
            id: "x".into(),
            pid: 999_999,
            args: vec![],
            started_at: "".into(),
            finished_at: None,
            exit_code,
            log: PathBuf::from("/tmp/x.log"),
        };
        assert_eq!(job_status(&mk(Some(0))), "done");
        assert_eq!(job_status(&mk(Some(1))), "failed");
        assert_eq!(job_status(&mk(None)), "stopped");
    }
}
