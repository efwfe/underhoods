//! 端到端测试：本地假 GitHub、本地 git 仓库、假 agent。
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU32, Ordering},
    thread,
};

static N: AtomicU32 = AtomicU32::new(0);

struct Env {
    dir: PathBuf,
    api: String,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().into()
}

/// 所有仓库都返回同样的元数据；`old/name` 模拟改名。
fn server() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let mut h = String::new();
            while r.read_line(&mut h).unwrap() > 2 {
                h.clear();
            }
            let path = first.split(' ').nth(1).unwrap().to_string();
            let (code, body) = if path.contains("/issues/404") {
                (404, json!({}))
            } else if path.contains("/issues/") {
                let n = path.rsplit('/').next().unwrap();
                (
                    200,
                    json!({"html_url": format!("https://github.com/acme/widget/issues/{n}"), "title": "t", "state": "open", "comments": 0, "body": "b"}),
                )
            } else if path.contains("/issues") {
                (
                    200,
                    json!([{"html_url": "https://github.com/acme/widget/issues/1", "title": "t", "state": "open", "comments": 2, "body": null}]),
                )
            } else if path.contains("missing") {
                (404, json!({}))
            } else {
                let name = path
                    .trim_start_matches("/repos/")
                    .replace("old/name", "acme/widget");
                (
                    200,
                    json!({"full_name": name, "description": "Multi-agent toolkit", "topics": ["agents", "python"],
                    "language": "Rust", "license": null, "stargazers_count": 7, "archived": false}),
                )
            };
            let body = body.to_string();
            write!(s, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    addr
}

fn env() -> Env {
    let dir = std::env::temp_dir().join(format!(
        "unders-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    for r in ["acme/widget", "other/widget"] {
        let repo = dir.join("git").join(r);
        fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
        fs::write(repo.join("main.rs"), "one\ntwo\nthree\n").unwrap();
        fs::write(repo.join("README.md"), "hello\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "x"]);
    }
    Env { dir, api: server() }
}

impl Env {
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_uh"))
            .args(args)
            .env("HOME", self.dir.join("user"))
            .env("UNDERS_HOME", self.home())
            .env("UNDERS_GITHUB_API", &self.api)
            .env(
                "UNDERS_GIT_BASE",
                format!("file://{}", self.dir.join("git").display()),
            )
            .env_remove("GITHUB_TOKEN")
            .output()
            .unwrap()
    }
    fn home(&self) -> PathBuf {
        self.dir.join("home")
    }
    fn ok(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(
            o.status.success(),
            "{args:?}: {}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8(o.stdout).unwrap()
    }
    fn fail(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(!o.status.success(), "{args:?} 应当失败");
        String::from_utf8(o.stderr).unwrap()
    }
    fn json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.ok(args)).unwrap()
    }
    /// 假 agent：第一次写入 `first`，之后写入 `then`，内容是证据的行号。
    fn agent(&self, first: &str, then: &str) {
        self.agent_with(first, then, "");
    }
    /// `hook` 是写记录之前执行的 shell 片段。
    fn agent_with(&self, first: &str, then: &str, hook: &str) {
        self.ok(&["init"]);
        let script = self.dir.join("agent.sh");
        fs::write(
            &script,
            AGENT
                .replace("DIR", &self.dir.display().to_string())
                .replace("HOOK", hook)
                .replace("FIRST", first)
                .replace("THEN", then),
        )
        .unwrap();
        fs::write(
            self.home().join("config.yaml"),
            format!(
                "agent:\n  command: sh\n  retry_wait_seconds: 0\n  args: ['{}', '{{repo}}']\n",
                script.display()
            ),
        )
        .unwrap();
    }
}

const AGENT: &str = r##"
cat > prompt.txt
D='DIR'
if [ -f input/claims.json ]; then
  echo review >> "$D/calls"
  test ! -e ../review/prompt-analysis && { test -f input/issues.json || test -d input/decisions; } && test -f method/roles/skeptic.md || exit 4
  [ -f "$D/review-fails" ] && { echo reviewer down; exit 9; }
  grep -c '"claim":' input/claims.json >> "$D/claims"
  V=$(cat "$D/verdict" 2>/dev/null || echo pass)
  sed -n 's/^    "claim": "\(.*\)",$/\1/p' input/claims.json | while read -r c; do
    v=pass; case "$c" in *limitation*|merge/*) v=$V;; esac
    printf '%s{"claim":"%s","verdict":"%s","reason":"看了 main.rs:1"}' "$s" "$c" "$v"; s=,
  done > body
  mkdir -p out; { printf '['; cat body; printf ']'; } > out/verdicts.json
  exit 0
fi
if [ -f input/stats.json ]; then
  echo synth >> "$D/calls"
  . "$D/synth.sh"
  exit 0
fi
echo analyze >> "$D/calls"
echo '{"type":"result","is_error":false,"total_cost_usd":0.25,"usage":{"input_tokens":100,"output_tokens":10}}'
p=$(basename "$1"); r=$(sed -n 's/^仓库：//p' prompt.txt)
HOOK
test -f input/issues.json && test -f protocol/SPEC.md && test -f "$1/main.rs" || exit 3
c=$(git -C "$1" rev-parse HEAD)
if [ -f seen ]; then L=THEN; else L=FIRST; touch seen; fi
E="evidence:
  - {id: e1, level: code, url: '$r/blob/$c/main.rs#$L', supports: s}$H"
cat > out/projects/$p.md <<X
---
type: project
id: $p
protocol_version: "0.1.0"
name: Widget
repo: $r
commit: "$c"
analyzed_on: "2026-01-01"
lineage: $p
depth: partial
scope: {included: [a], excluded: []}
metaphor: m
concepts: [{name: n, meaning: m}]
invariants: [{rule: r, evidence: [e1]}]
control: {framework: a, developer: b, model: c}
non_goals: []
breakdowns: []
$E
---

正文
X
cat > out/decisions/$p--control-loop-termination.md <<X
---
type: decision
id: $p--control-loop-termination
protocol_version: "0.1.0"
project: $p
problem: control-loop-termination
status: adopted
summary: 量子式终止
choices: [{facet: budget, pattern: step-budget, support: default, evidence: [e1]}]
rationale: {text: t, evidence: [e1]}
alternatives: []
benefits: []
costs: []
limitations: [{when: w, then: t, evidence: [e1$R]}]
$E
confidence: low
open_questions: []
---

正文
X
if [ -f input/knowledge/patterns/step-budget.md ]; then
  cp input/knowledge/patterns/step-budget.md out/patterns/ && echo 篡改 >> out/patterns/step-budget.md
fi
"##;
const P: &str = "control-loop-termination";

#[test]
fn seed_knowledge_is_valid_and_rebuild_is_stable() {
    let e = env();
    assert_eq!(e.json(&["list", "--json"]).as_array().unwrap().len(), 3);
    assert!(e
        .json(&["list", "--json"])
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["status"] == "analyzed"));
    assert!(e.ok(&["check"]).contains("0 处问题"));
    let q = e
        .home()
        .join("knowledge/problems/control-loop-termination.md");
    // 与内置记录逐字一致，说明 Rust 算出的共识和原来的相同。
    assert_eq!(
        fs::read_to_string(&q).unwrap(),
        include_str!("../knowledge/problems/control-loop-termination.md")
    );
    let before = fs::read(e.home().join("index.json")).unwrap();
    e.ok(&["rebuild"]);
    assert_eq!(before, fs::read(e.home().join("index.json")).unwrap());
}

#[test]
fn add_classifies_dedupes_and_removes() {
    let e = env();
    let out = e.ok(&["add", "https://github.com/acme/widget"]);
    assert!(
        out.contains("ai-agent") && out.contains("标签 agents"),
        "{out}"
    );
    fs::remove_dir_all(e.home().join("repos/widget")).unwrap();
    assert!(e.ok(&["add", "ACME/widget"]).contains("已收集过"));
    assert!(e.home().join("repos/widget/main.rs").exists());
    assert!(e.ok(&["add", "old/name"]).contains("已改名"));
    e.ok(&["add", "other/widget"]);
    assert_eq!(
        e.json(&["show", "other-widget", "--json"])["entry"]["repo"],
        "https://github.com/other/widget"
    );
    let l = e.json(&[
        "list", "--domain", "ai-agent", "--label", "python", "--json",
    ]);
    assert_eq!(
        l.as_array()
            .unwrap()
            .iter()
            .filter(|p| p["status"] == "collected")
            .count(),
        2
    );
    assert_eq!(
        e.json(&["search", "toolkit", "--json"])
            .as_array()
            .unwrap()
            .len(),
        2
    );

    assert!(e
        .fail(&["classify", "widget", "--set", "nope"])
        .contains("没有领域"));
    e.ok(&["classify", "widget", "--set", "security,database"]);
    e.ok(&["classify", "--all"]);
    assert_eq!(
        e.json(&["show", "widget", "--json"])["entry"]["domains"],
        json!(["security", "database"])
    );
    e.ok(&["classify", "widget", "--auto"]);
    assert_eq!(
        e.json(&["show", "widget", "--json"])["entry"]["domains"],
        json!(["ai-agent"])
    );

    e.ok(&["remove", "widget"]);
    assert!(!e.home().join("repos/widget").exists());
    e.fail(&["show", "widget"]);
    assert!(e.fail(&["add", "acme/missing"]).contains("找不到"));
    assert!(e
        .fail(&["add", "https://gitlab.com/a/b"])
        .contains("不是 GitHub"));
}

#[test]
fn analyze_imports_then_goes_stale_and_recovers() {
    let e = env();
    e.agent("L1-L2", "L1-L2");
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P]);
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "analyzed");
    assert!(e.ok(&["check"]).contains("核对了 2 条"));
    // 共识样本由工具更新；共享的模式不会被 agent 改写。
    let q = e.json(&["show", P, "--json"]);
    assert!(q["record"]["consensus"]["facets"][1]["sample"]
        .as_array()
        .unwrap()
        .contains(&json!("widget")));
    assert!(
        !fs::read_to_string(e.home().join("knowledge/patterns/step-budget.md"))
            .unwrap()
            .contains("篡改")
    );
    assert_eq!(
        e.json(&["search", "量子式", "--json"])[0]["id"],
        format!("widget--{P}")
    );
    assert!(!e.home().join("staging/widget").exists());

    let repo = e.dir.join("git/acme/widget");
    fs::write(repo.join("main.rs"), "1\n2\n3\n4\n").unwrap();
    git(&repo, &["commit", "-qam", "y"]);
    assert!(e.ok(&["update", "widget"]).contains("重新分析"));
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "stale");
    // 不指定问题时，过期的决策会一起重查，旧记录有备份。
    e.ok(&["analyze", "widget"]);
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "analyzed");
    assert!(e.home().join("backup").exists());

    // 移除再收集，沿用原来的 id 和分析。
    e.ok(&["remove", "widget"]);
    e.ok(&["add", "acme/widget"]);
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "analyzed");
}

#[test]
fn bad_evidence_is_retried_once_then_rejected() {
    let e = env();
    e.agent("L1-L99", "L1-L3");
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P]);

    let e = env();
    e.agent("L1-L99", "L1-L99");
    e.ok(&["add", "acme/widget"]);
    let err = e.fail(&["analyze", "widget", "--problem", P]);
    assert!(
        err.contains("超出 main.rs") && err.contains("没有改动"),
        "{err}"
    );
    assert!(!e.home().join("knowledge/projects/widget.md").exists());
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "collected");
    assert!(e.home().join("staging/widget/analysis/out").exists());
}

#[test]
fn missing_answers_and_agent_failure_change_nothing() {
    let e = env();
    e.agent("L1", "L1");
    e.ok(&["add", "acme/widget"]);
    let err = e.fail(&[
        "analyze",
        "widget",
        "--problem",
        P,
        "--problem",
        "tool-definition-execution",
    ]);
    assert!(err.contains("缺少 decision"), "{err}");
    fs::write(e.dir.join("agent.sh"), "echo boom; exit 9\n").unwrap();
    assert!(e.fail(&["analyze", "widget"]).contains("boom"));
    assert!(!e.home().join("knowledge/projects/widget.md").exists());
    assert!(e
        .fail(&["analyze", "widget", "--problem", "../x"])
        .contains("不合法"));
}

#[test]
fn refresh_keeps_user_data_and_skill_installs() {
    let e = env();
    e.ok(&["init"]);
    let spec = e.home().join("protocol/SPEC.md");
    let vocab = e.home().join("protocol/vocab/problems.yaml");
    fs::write(&spec, "old").unwrap();
    let mine = fs::read_to_string(&vocab).unwrap()
        + "- {id: mine, name: 我的, status: proposed, aliases: [], domains: [security]}\n";
    fs::write(&vocab, &mine).unwrap();
    fs::remove_file(e.home().join("knowledge/projects/smolagents.md")).unwrap();
    e.ok(&["init", "--refresh"]);
    assert_ne!(fs::read_to_string(&spec).unwrap(), "old");
    assert!(fs::read_to_string(&vocab).unwrap().contains("我的"));
    assert!(!e.home().join("knowledge/projects/smolagents.md").exists());
    fs::create_dir_all(e.dir.join("user/.claude")).unwrap();
    fs::create_dir_all(e.dir.join("user/.codex")).unwrap();
    fs::create_dir_all(e.dir.join("user/.pi")).unwrap();
    e.ok(&["install-skill"]);
    let ssot = e.dir.join("user/.agents/skills/underhoods/SKILL.md");
    assert!(ssot.is_file());
    assert!(e.dir.join("user/.claude/skills/underhoods/SKILL.md").exists());
    assert!(e.dir.join("user/.codex/skills/underhoods/SKILL.md").exists());
    assert!(e.dir.join("user/.pi/agent/skills/underhoods/SKILL.md").exists());
    assert!(!e.dir.join("user/.cursor/skills/underhoods/SKILL.md").exists());
    #[cfg(unix)]
    assert!(fs::symlink_metadata(e.dir.join("user/.pi/agent/skills/underhoods/SKILL.md"))
        .unwrap()
        .file_type()
        .is_symlink());
    #[cfg(unix)]
    assert!(fs::symlink_metadata(e.dir.join("user/.claude/skills/underhoods/SKILL.md"))
        .unwrap()
        .file_type()
        .is_symlink());
    let custom_dir = e.dir.join("custom-skills");
    e.ok(&["install-skill", "--dir", custom_dir.to_str().unwrap()]);
    assert!(custom_dir.join("underhoods/SKILL.md").is_file());
    assert!(e.ok(&["install-skill", "--list"]).contains("claude"));
    e.ok(&["install-skill", "--uninstall", "--target", "codex"]);
    assert!(!e.dir.join("user/.codex/skills/underhoods/SKILL.md").exists());
    e.ok(&["install-skill", "--uninstall", "--target", "all"]);
    assert!(!ssot.exists());
    assert!(!e.dir.join("user/.claude/skills/underhoods/SKILL.md").exists());
}

/// 等到两个任务都已开始才继续；若是串行执行，第一个会超时失败。
fn meet(e: &Env) -> String {
    let d = e.dir.join("started");
    fs::create_dir_all(&d).unwrap();
    format!(
        "touch '{0}'/$p; i=0; while [ $(ls '{0}' | wc -l) -lt 2 ]; do i=$((i+1)); [ $i -gt 100 ] && exit 7; sleep 0.1; done",
        d.display()
    )
}

fn assert_both(e: &Env) {
    let index: Value =
        serde_json::from_str(&fs::read_to_string(e.home().join("index.json")).unwrap()).unwrap();
    for id in ["widget", "other-widget"] {
        assert_eq!(e.json(&["show", id, "--json"])["status"], "analyzed");
        assert!(index["projects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == id && p["status"] == "analyzed"));
    }
    let q = e.json(&["show", P, "--json"]);
    let sample = q["record"]["consensus"]["facets"][1]["sample"]
        .as_array()
        .unwrap()
        .clone();
    assert!(sample.contains(&json!("widget")) && sample.contains(&json!("other-widget")));
    assert!(e.ok(&["check"]).contains("0 处问题"));
}

#[test]
fn many_projects_run_in_parallel() {
    let e = env();
    e.agent_with("L1", "L1", &meet(&e));
    e.ok(&["add", "acme/widget", "other/widget", "acme/widget"]);
    let out = e.ok(&[
        "analyze",
        "widget",
        "other-widget",
        "widget",
        "--problem",
        P,
    ]);
    assert!(out.contains("共 2 个项目，成功 2，失败 0"), "{out}");
    assert_both(&e);
    assert!(e.ok(&["analyze", "--pending"]).contains("没有待分析"));
}

#[test]
fn separate_processes_do_not_lose_writes() {
    let e = env();
    e.agent_with("L1", "L1", &meet(&e));
    e.ok(&["add", "acme/widget", "other/widget"]);
    thread::scope(|s| {
        for id in ["widget", "other-widget"] {
            let e = &e;
            s.spawn(move || e.ok(&["analyze", id, "--problem", P]));
        }
    });
    assert_both(&e);
}

#[test]
fn one_failure_does_not_stop_others() {
    let e = env();
    e.agent_with("L1", "L1", "[ $p = widget ] && { echo boom; exit 9; }");
    let err = e.fail(&["add", "acme/missing", "acme/widget", "other/widget"]);
    assert!(err.contains("acme/missing 收集失败"), "{err}");
    let err = e.fail(&[
        "analyze",
        "--pending",
        "--domain",
        "ai-agent",
        "--problem",
        P,
    ]);
    assert!(
        err.contains("[widget] 失败") && err.contains("boom"),
        "{err}"
    );
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "collected");
    assert_eq!(
        e.json(&["show", "other-widget", "--json"])["status"],
        "analyzed"
    );
    assert!(e
        .fail(&["analyze", "other-widget", "nope"])
        .contains("没有收集过"));
}

#[test]
fn new_problem_is_defined_by_one_project_first() {
    let e = env();
    // 两个任务若重叠，mkdir 会失败并留下 overlap。
    let d = e.dir.join("busy");
    e.agent_with(
        "L1",
        "L1",
        &format!(
            "mkdir '{0}' || touch '{0}-overlap'; sleep 0.5; rmdir '{0}'; exit 9",
            d.display()
        ),
    );
    e.ok(&["add", "acme/widget", "other/widget"]);
    let err = e.fail(&[
        "analyze",
        "widget",
        "other-widget",
        "--problem",
        "storage-layout",
    ]);
    assert!(
        err.contains("先由一个项目定义新问题 storage-layout"),
        "{err}"
    );
    assert!(err.contains("2 个项目没有完成"));
    assert!(!e.dir.join("busy-overlap").exists());
}

#[test]
fn same_project_cannot_be_analyzed_twice_at_once() {
    let e = env();
    let flag = e.dir.join("running");
    e.agent_with("L1", "L1", &format!("touch '{}'; sleep 2", flag.display()));
    e.ok(&["add", "acme/widget"]);
    thread::scope(|s| {
        let first = s.spawn(|| e.ok(&["analyze", "widget", "--problem", P]));
        while !flag.exists() && !first.is_finished() {
            thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(e
            .fail(&["analyze", "widget", "--problem", P])
            .contains("另一个 uh"));
        assert!(e.fail(&["remove", "widget"]).contains("另一个 uh"));
        first.join().unwrap();
    });
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "analyzed");
}

impl Env {
    fn calls(&self) -> String {
        fs::read_to_string(self.dir.join("calls"))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn put(&self, name: &str, text: &str) {
        fs::write(self.dir.join(name), text).unwrap();
    }
    fn decision(&self) -> Value {
        self.json(&["show", &format!("widget--{P}"), "--json"])["record"].clone()
    }
}

#[test]
fn review_passes_and_is_recorded() {
    let e = env();
    e.agent("L1", "L1");
    e.ok(&["add", "acme/widget"]);
    let out = e.ok(&["analyze", "widget", "--problem", P]);
    assert!(out.contains("复核通过 4 条"), "{out}");
    assert_eq!(e.calls(), "analyze review");
    assert_eq!(e.decision()["x-review"]["passed"], 4);
    let l = e.json(&["list", "--json"]);
    let w = l
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "widget")
        .unwrap();
    assert_eq!((&w["reviewed"], &w["decisions"]), (&json!(1), &json!(1)));
    let view = fs::read_to_string(e.home().join("knowledge/views/comparison.md")).unwrap();
    assert!(view.contains("widget--control-loop-termination.md) |") && view.contains("（未复核）"));
    let u = e.json(&["usage", "--json"]);
    assert_eq!(
        (&u[0]["calls"], &u[0]["unreported"], &u[0]["cost_usd"]),
        (&json!(2), &json!(1), &json!(0.25))
    );
    assert!(e.ok(&["usage"]).contains("widget"));
    assert!(e.ok(&["check"]).contains("0 处问题"));
}

#[test]
fn downgraded_claims_are_revised_once_then_marked() {
    let e = env();
    e.agent("L1", "L1");
    e.put("verdict", "downgrade");
    e.ok(&["add", "acme/widget"]);
    let out = e.ok(&["analyze", "widget", "--problem", P]);
    assert!(out.contains("降级 1 条"), "{out}");
    assert_eq!(e.calls(), "analyze review analyze review");
    // 第二次只复核有异议的那一条。
    assert_eq!(fs::read_to_string(e.dir.join("claims")).unwrap(), "6\n1\n");
    let d = e.decision();
    assert_eq!(d["x-review"]["passed"], 3);
    assert_eq!(
        d["x-review"]["downgraded"][0]["claim"],
        format!("widget--{P}#limitation-1")
    );
    assert!(e.ok(&["check"]).contains("0 处问题"));
}

#[test]
fn refuted_claims_block_import_and_resume() {
    let e = env();
    e.agent("L1", "L1");
    e.put("verdict", "refute");
    e.ok(&["add", "acme/widget"]);
    let err = e.fail(&["analyze", "widget", "--problem", P]);
    assert!(err.contains("1 条结论被复核推翻"), "{err}");
    assert!(!e.home().join("knowledge/projects/widget.md").exists());
    e.put("verdict", "pass");
    let o = e.run(&["analyze", "widget", "--problem", P]);
    assert!(o.status.success() && String::from_utf8_lossy(&o.stderr).contains("断点"));
    assert_eq!(e.calls(), "analyze review analyze review analyze review");
}

#[test]
fn resume_skips_finished_steps_and_fresh_restarts() {
    let e = env();
    e.agent("L1", "L1");
    e.put("review-fails", "");
    e.ok(&["add", "acme/widget"]);
    assert!(e
        .fail(&["analyze", "widget", "--problem", P])
        .contains("reviewer down"));
    assert!(e
        .fail(&["analyze", "widget", "--problem", P, "--fresh"])
        .contains("reviewer down"));
    assert_eq!(e.calls(), "analyze review analyze review");
    fs::remove_file(e.dir.join("review-fails")).unwrap();
    e.ok(&["analyze", "widget", "--problem", P]);
    assert_eq!(e.calls(), "analyze review analyze review review");
}

#[test]
fn unreviewed_records_can_be_reviewed_later() {
    let e = env();
    // 草稿自称复核过也不算数。
    e.agent_with(
        "L1",
        "L1",
        "R=\"]}]\nx-review: {passed: 99}\nx-n: [{a: [1\"",
    );
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P, "--no-review"]);
    assert_eq!(e.calls(), "analyze");
    assert!(e.decision()["x-review"].is_null());
    e.ok(&["review", "widget"]);
    assert_eq!(e.calls(), "analyze review");
    assert_eq!(e.decision()["x-review"]["passed"], 4);
    e.ok(&["add", "other/widget"]);
    assert!(e
        .fail(&["review", "other-widget"])
        .contains("没有可复核的分析"));
}

#[test]
fn cited_issues_must_be_in_the_material() {
    let cite = |n: u32| {
        format!("R=', e2'; H=\"\n  - {{id: e2, level: history, url: 'https://github.com/acme/widget/issues/{n}', accessed: '2026-01-01', state: open, supports: s}}\"")
    };
    let e = env();
    e.agent_with("L1", "L1", &cite(77));
    e.ok(&["add", "acme/widget"]);
    let err = e.fail(&["analyze", "widget", "--problem", P]);
    assert!(err.contains("issues/77 不在"), "{err}");
    e.agent_with("L1", "L1", &cite(1));
    e.ok(&["analyze", "widget", "--problem", P]);
    // 复核旧记录时，按编号补取它引用过的 issue；不存在的会报错。
    let path = e.home().join(format!("knowledge/decisions/widget--{P}.md"));
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("issues/1'", "issues/77'")).unwrap();
    e.ok(&["review", "widget"]);
    fs::write(&path, text.replace("issues/1'", "issues/404'")).unwrap();
    assert!(e.fail(&["review", "widget"]).contains("issue #404"));
}

#[test]
fn transient_errors_retry_but_quota_and_timeout_stop() {
    let e = env();
    let once =
        |m: &str| format!("[ -f \"$D/once\" ] || {{ touch \"$D/once\"; echo '{m}' >&2; exit 1; }}");
    e.agent_with("L1", "L1", &once("API Error: 529 overloaded"));
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P]);
    assert_eq!(e.calls(), "analyze analyze review");

    let e = env();
    e.agent_with("L1", "L1", &once("You have hit your limit"));
    e.ok(&["add", "acme/widget"]);
    assert!(e
        .fail(&["analyze", "widget", "--problem", P])
        .contains("额度已用完"));
    assert_eq!(e.calls(), "analyze");
    let c = e.home().join("config.yaml");
    let text = fs::read_to_string(&c).unwrap();
    fs::write(&c, format!("{text}  timeout_minutes: 0\n")).unwrap();
    assert!(e
        .fail(&["analyze", "widget", "--problem", P])
        .contains("已终止"));
    fs::write(&c, text).unwrap();
    e.ok(&["analyze", "widget", "--problem", P]);
}

#[test]
fn related_projects_are_hinted_and_merged() {
    let e = env();
    let repo = e.dir.join("git/other/widget");
    fs::write(
        repo.join("README.md"),
        "The successor of https://github.com/acme/widget\n",
    )
    .unwrap();
    git(&repo, &["commit", "-qam", "r"]);
    e.agent("L1", "L1");
    e.ok(&["add", "acme/widget", "other/widget"]);
    let out = e.ok(&["analyze", "widget", "other-widget", "--problem", P]);
    assert!(out.contains("可能同源（README 提到"), "{out}");
    assert!(e.ok(&["check"]).contains("可能同源"));
    let n = || {
        let i: Value =
            serde_json::from_str(&fs::read_to_string(e.home().join("index.json")).unwrap())
                .unwrap();
        i["problems"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == P)
            .unwrap()["facets"][1]["samples"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(n(), 5);
    e.ok(&["lineage", "other-widget", "widget"]);
    assert_eq!(n(), 4);
    assert!(!e.ok(&["check"]).contains("可能同源"));
}

/// 造一个重复的模式 turn-cap，让 smolagents 改用它。
fn duplicate(e: &Env) {
    e.agent("L1", "L1");
    let k = e.home().join("knowledge");
    let t = fs::read_to_string(k.join("patterns/step-budget.md")).unwrap();
    fs::write(
        k.join("patterns/turn-cap.md"),
        t.replace("id: step-budget", "id: turn-cap")
            .replace("name: ", "name: 又一个"),
    )
    .unwrap();
    let d = k.join(format!("decisions/smolagents--{P}.md"));
    let t = fs::read_to_string(&d).unwrap();
    assert!(t.contains("pattern: step-budget"));
    fs::write(&d, t.replace("pattern: step-budget", "pattern: turn-cap")).unwrap();
    e.ok(&["rebuild"]);
}

const MERGE: &str = r#"echo '[{"from":"step-budget","into":"turn-cap","reason":"都是框架数步数"}]' > out/merges.json
"#;

#[test]
fn synthesis_merges_patterns_and_updates_text() {
    let e = env();
    duplicate(&e);
    let index = || -> Value {
        serde_json::from_str(&fs::read_to_string(e.home().join("index.json")).unwrap()).unwrap()
    };
    let facet = || {
        let i = index();
        let p = i["problems"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == P)
            .unwrap()
            .clone();
        (
            p["facets"][1]["leading"].clone(),
            p["needs_synthesis"].clone(),
        )
    };
    assert_eq!(facet(), (json!(["step-budget"]), json!(true)));
    e.put("synth.sh", &format!("{MERGE}echo '新的解释' >> out/problems/{P}.md\necho '覆盖双方' >> out/patterns/turn-cap.md\n"));
    let out = e.ok(&["synthesize", P]);
    assert!(
        out.contains("合并到 turn-cap") && out.contains("复核通过 3 条"),
        "{out}"
    );
    assert_eq!(e.calls(), "synth review");

    let k = e.home().join("knowledge");
    assert!(!k.join("patterns/step-budget.md").exists());
    for d in fs::read_dir(k.join("decisions")).unwrap() {
        assert!(!fs::read_to_string(d.unwrap().path())
            .unwrap()
            .contains("pattern: step-budget"));
    }
    assert_eq!(facet(), (json!(["turn-cap"]), json!(false)));
    let q = fs::read_to_string(k.join(format!("problems/{P}.md"))).unwrap();
    assert!(q.contains("新的解释") && q.contains("x-synthesis:"));
    let vocab = fs::read_to_string(e.home().join("protocol/vocab/patterns.yaml")).unwrap();
    assert!(vocab.contains("- step-budget") && !vocab.contains("id: step-budget"));
    // 原来的复核标记还在，旧文件有备份。
    assert_eq!(
        e.json(&["show", &format!("smolagents--{P}"), "--json"])["record"]["x-review"]["passed"],
        8
    );
    let bak = fs::read_dir(e.home().join("backup"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(bak.join("patterns/step-budget.md").exists());
    assert!(e.ok(&["check"]).contains("0 处问题"));

    // 之后的分析再用旧名字会被拦下，并告诉它新名字。
    e.ok(&["add", "acme/widget"]);
    assert!(e
        .fail(&["analyze", "widget", "--problem", P])
        .contains("step-budget 已合并到 turn-cap"));
}

#[test]
fn synthesis_rejects_forbidden_changes() {
    let e = env();
    e.agent("L1", "L1");
    let m = "multi-agent-collaboration";
    // OpenAI Agents SDK 把 handoff 和 agent-as-tool 列为两种做法，不能合并。
    e.put("synth.sh", &format!(
        r#"echo '[{{"from":"handoff","into":"agent-as-tool","reason":"x"}},{{"from":"isolated-context","into":"subgraph-as-node","reason":"x"}}]' > out/merges.json
sed -i 's/^name: .*/name: 改名/' out/problems/{m}.md
sed 's/^id: .*/id: brand-new/' out/patterns/subgraph-as-node.md > out/patterns/brand-new.md
"#));
    let before = fs::read_to_string(e.home().join("index.json")).unwrap();
    let err = e.fail(&["synthesize", m]);
    for want in [
        "列为两种不同的做法",
        "属于不同的子问题",
        "不能修改 name",
        "不能新建",
    ] {
        assert!(err.contains(want), "缺少「{want}」：{err}");
    }
    assert_eq!(e.calls(), "synth synth");
    assert_eq!(
        before,
        fs::read_to_string(e.home().join("index.json")).unwrap()
    );
    e.put("synth.sh", ":");
    assert!(e
        .fail(&["synthesize", m, "--fresh"])
        .contains("没有写出 out/merges.json"));
    assert!(e.fail(&["synthesize", "nope"]).contains("没有问题"));
}

#[test]
fn refuted_merge_changes_nothing() {
    let e = env();
    duplicate(&e);
    e.put("synth.sh", MERGE);
    e.put("verdict", "refute");
    assert!(e.fail(&["synthesize", P]).contains("复核推翻"));
    assert_eq!(e.calls(), "synth review synth review");
    assert!(e.home().join("knowledge/patterns/step-budget.md").exists());
}

#[test]
fn synthesis_stops_when_decisions_change_meanwhile() {
    let e = env();
    e.agent("L1", "L1");
    let d = e
        .home()
        .join(format!("knowledge/decisions/langgraph--{P}.md"));
    e.put(
        "synth.sh",
        &format!(
            "echo '[]' > out/merges.json\necho '追加' >> '{}'\n",
            d.display()
        ),
    );
    assert!(e.fail(&["synthesize", P]).contains("已过时"));
    // 没有改动时不需要复核；综合后不再列为待综合。
    e.put("synth.sh", "echo '[]' > out/merges.json");
    let out = e.ok(&["synthesize", "--pending"]);
    assert!(out.contains("没有需要修改的内容"), "{out}");
    assert_eq!(e.calls(), "synth synth synth synth");
    assert!(e.ok(&["synthesize", "--pending"]).contains("没有待综合"));
}

#[test]
fn analysis_can_chain_into_synthesis() {
    let e = env();
    e.agent("L1", "L1");
    e.put("synth.sh", "echo '[]' > out/merges.json");
    e.ok(&["add", "acme/widget", "other/widget"]);
    assert!(e
        .ok(&["analyze", "widget", "--problem", P])
        .contains(&format!("uh synthesize {P}")));
    e.ok(&["analyze", "other-widget", "--problem", P, "--synthesize"]);
    assert_eq!(e.calls(), "analyze review analyze review synth");
    assert!(!e
        .ok(&["synthesize", "--pending", "--no-review"])
        .contains(P));
}

// ---- 以下是代码审查发现的问题的回归测试 ----

impl Env {
    fn decision_path(&self, project: &str) -> PathBuf {
        self.home()
            .join(format!("knowledge/decisions/{project}--{P}.md"))
    }
    fn edit(&self, path: &Path, from: &str, to: &str) {
        let t = fs::read_to_string(path).unwrap();
        assert!(t.contains(from), "{} 里没有 {from}", path.display());
        fs::write(path, t.replace(from, to)).unwrap();
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_uh"));
        c.args(args)
            .env("HOME", self.dir.join("user"))
            .env("UNDERS_HOME", self.home())
            .env("UNDERS_GITHUB_API", &self.api)
            .env(
                "UNDERS_GIT_BASE",
                format!("file://{}", self.dir.join("git").display()),
            )
            .env_remove("GITHUB_TOKEN");
        c
    }
    fn new_commit(&self, repo: &str) {
        let repo = self.dir.join("git").join(repo);
        fs::write(repo.join("main.rs"), "1\n2\n3\n4\n").unwrap();
        git(&repo, &["commit", "-qam", "next"]);
    }
}

fn wait_for(what: &str, ok: impl Fn() -> bool) {
    for _ in 0..200 {
        if ok() {
            return;
        }
        thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("等不到：{what}");
}

#[test]
fn merge_handles_unusual_yaml_and_foreign_urls() {
    let e = env();
    duplicate(&e);
    e.edit(
        &e.decision_path("langgraph"),
        "pattern: step-budget",
        "\"pattern\": step-budget",
    );
    // 仓库自己的文档恰好也叫 patterns/step-budget.md，不能被改写。
    let other = e
        .home()
        .join("knowledge/decisions/langgraph--state-persistence.md");
    let url = "https://example.com/docs/patterns/step-budget.md";
    e.edit(
        &other,
        "\n---\n\n",
        &format!("\n---\n\n见 {url} 和 [模式](../patterns/step-budget.md)。\n\n"),
    );
    e.put("synth.sh", MERGE);
    e.ok(&["synthesize", P]);
    assert!(e.ok(&["check"]).contains("0 处问题"));
    let t = fs::read_to_string(&other).unwrap();
    assert!(
        t.contains(url) && t.contains("](../patterns/turn-cap.md)"),
        "{t}"
    );
}

#[test]
fn odd_consensus_yaml_does_not_break_rebuild() {
    let e = env();
    e.ok(&["init"]);
    let q = e.home().join(format!("knowledge/problems/{P}.md"));
    let original = fs::read_to_string(&q).unwrap();
    let i = original.find("consensus:").unwrap();
    let j = original[i..].find("\ntags:").unwrap() + i;
    for odd in [
        "\"consensus\": {as_of: '2026-01-01', facets: []}",
        "consensus:\n  as_of: '2026-01-01'\n\n  facets: []",
    ] {
        let t = format!("{}{odd}{}", &original[..i], &original[j..]);
        for t in [t.clone(), t.replace('\n', "\r\n")] {
            fs::write(&q, t).unwrap();
            e.ok(&["rebuild"]);
            let c = e.json(&["show", P, "--json"])["record"]["consensus"].clone();
            assert_eq!(c["facets"].as_array().unwrap().len(), 3, "{odd}");
            assert!(e.ok(&["check"]).contains("0 处问题"));
        }
    }
}

#[test]
fn quoted_review_mark_is_not_trusted() {
    let e = env();
    e.agent_with(
        "L1",
        "L1",
        "R=\"]}]\n\\\"x-review\\\": {passed: 99}\nx-n: [{a: [1\"",
    );
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P, "--no-review"]);
    assert!(e.decision()["x-review"].is_null());
}

#[test]
fn no_review_works_when_resuming_at_review() {
    let e = env();
    e.agent("L1", "L1");
    e.put("review-fails", "");
    e.ok(&["add", "acme/widget"]);
    e.fail(&["analyze", "widget", "--problem", P]);
    e.ok(&["analyze", "widget", "--problem", P, "--no-review"]);
    assert_eq!(e.calls(), "analyze review");
}

#[test]
fn chosen_lineage_survives_reanalysis() {
    let e = env();
    e.agent("L1", "L1");
    e.ok(&["add", "acme/widget", "other/widget"]);
    e.ok(&["analyze", "widget", "other-widget", "--problem", P]);
    e.ok(&["lineage", "other-widget", "widget"]);
    e.new_commit("other/widget");
    e.ok(&["update", "other-widget"]);
    e.ok(&["analyze", "other-widget"]);
    let v = e.json(&["show", "other-widget", "--json"]);
    assert_eq!(
        (&v["status"], &v["record"]["lineage"]),
        (&json!("analyzed"), &json!("widget"))
    );
}

#[test]
fn resumed_review_does_not_undo_edits() {
    let e = env();
    e.agent("L1", "L1");
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P, "--no-review"]);
    e.put("review-fails", "");
    e.fail(&["review", "widget"]);
    e.edit(&e.decision_path("widget"), "量子式终止", "改正后的摘要");
    fs::remove_file(e.dir.join("review-fails")).unwrap();
    e.ok(&["review", "widget"]);
    assert_eq!(e.decision()["summary"], "改正后的摘要");
}

#[test]
fn renamed_repo_can_still_be_analyzed_and_reviewed() {
    let e = env();
    e.agent("L1", "L1");
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P]);
    e.edit(
        &e.home().join("registry/widget.yaml"),
        "acme/widget",
        "acme/gadget",
    );
    e.ok(&["review", "widget"]);
    let t = fs::read_to_string(e.decision_path("widget")).unwrap();
    assert!(t.contains("acme/gadget/blob/") && !t.contains("acme/widget/"));
    assert!(e.ok(&["check"]).contains("0 处问题"));
}

#[test]
fn deleted_issue_does_not_block_reanalysis() {
    let e = env();
    let cite = "R=', e2'; H=\"\n  - {id: e2, level: history, url: 'https://github.com/acme/widget/issues/1', accessed: '2026-01-01', state: open, supports: s}\"";
    e.agent_with("L1", "L1", cite);
    e.ok(&["add", "acme/widget"]);
    e.ok(&["analyze", "widget", "--problem", P]);
    e.edit(&e.decision_path("widget"), "issues/1'", "issues/404'");
    e.new_commit("acme/widget");
    e.ok(&["update", "widget"]);
    e.ok(&["analyze", "widget"]);
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "analyzed");
}

#[test]
fn numeric_ids_stay_strings() {
    let e = env();
    let repo = e.dir.join("git/acme/2048");
    fs::create_dir_all(&repo).unwrap();
    git(
        &e.dir,
        &[
            "clone",
            "-q",
            e.dir.join("git/acme/widget").to_str().unwrap(),
            repo.to_str().unwrap(),
        ],
    );
    git(&repo, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
    e.agent("L1", "L1");
    // 假 agent 写 id 时不加引号，这里补上。
    let script = e.dir.join("agent.sh");
    e.edit(&script, "id: $p\n", "id: \"$p\"\n");
    e.edit(&script, "lineage: $p\n", "lineage: \"$p\"\n");
    e.edit(&script, "project: $p\n", "project: \"$p\"\n");
    e.ok(&["add", "acme/2048"]);
    e.ok(&["analyze", "2048", "--problem", P]);
    assert!(e.ok(&["check"]).contains("0 处问题"));
    e.ok(&["lineage", "2048", "1024"]);
    assert_eq!(
        e.json(&["show", "2048", "--json"])["record"]["lineage"],
        "1024"
    );
    assert!(e.ok(&["check"]).contains("0 处问题"));
}

#[test]
fn stalled_download_does_not_block_others() {
    let e = env();
    e.ok(&["init"]);
    // 接受连接但从不回应的 git 服务器。
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let mut slow = e
        .command(&["add", "acme/widget"])
        .env("UNDERS_GIT_BASE", base)
        .spawn()
        .unwrap();
    let (_conn, _) = l.accept().unwrap();
    let mut other = e.command(&["rebuild"]).spawn().unwrap();
    let mut done = false;
    for _ in 0..100 {
        done = other.try_wait().unwrap().is_some();
        if done {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = (slow.kill(), slow.wait(), other.kill(), other.wait());
    assert!(done, "rebuild 被卡住的下载挡住了");
}

#[test]
fn same_repo_added_twice_at_once_is_stored_once() {
    let e = env();
    e.ok(&["init"]);
    let n = 4;
    let mut all: Vec<_> = (0..n)
        .map(|_| e.command(&["add", "acme/widget"]).spawn().unwrap())
        .collect();
    for c in &mut all {
        c.wait().unwrap();
    }
    let l = e.json(&["list", "--json"]);
    let same = l
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["repo"] == "https://github.com/acme/widget")
        .count();
    assert_eq!(same, 1);
}

#[test]
fn local_commit_is_enough_when_upstream_is_gone() {
    let e = env();
    e.agent("L1", "L1");
    e.ok(&["add", "acme/widget"]);
    fs::remove_dir_all(e.dir.join("git/acme/widget")).unwrap();
    e.ok(&["analyze", "widget", "--problem", P]);
    e.ok(&["review", "widget"]);
}

#[test]
fn add_applies_domain_to_collected_project() {
    let e = env();
    e.ok(&["add", "acme/widget"]);
    e.ok(&["add", "acme/widget", "--domain", "security"]);
    assert_eq!(
        e.json(&["show", "widget", "--json"])["entry"]["domains"],
        json!(["security"])
    );
    e.ok(&["add", "old/name", "--domain", "database"]);
    assert_eq!(
        e.json(&["show", "widget", "--json"])["entry"]["domains"],
        json!(["database"])
    );
}

#[test]
fn readme_is_picked_over_folders_and_translations() {
    let e = env();
    e.ok(&["add", "acme/widget"]);
    let r = e.home().join("repos/widget");
    fs::create_dir_all(r.join("readme_assets")).unwrap();
    fs::write(r.join("README.de.md"), "Kubernetes").unwrap();
    fs::write(r.join("README.md"), "a compiler").unwrap();
    let y = e.home().join("registry/widget.yaml");
    e.edit(&y, "Multi-agent toolkit", "nothing");
    e.edit(&y, "- agents", "- zzz");
    e.ok(&["classify", "widget"]);
    assert_eq!(
        e.json(&["show", "widget", "--json"])["entry"]["domains"],
        json!(["language-runtime"])
    );
}

/// 让 agent 再启动一个子进程；它活过 3 秒就会留下 late。
const SPAWN_CHILD: &str = "(sleep 3; touch \"$D/late\") & touch \"$D/started\"; wait";

#[test]
fn timeout_and_interrupt_stop_the_whole_agent() {
    let e = env();
    e.agent_with("L1", "L1", SPAWN_CHILD);
    e.ok(&["add", "acme/widget"]);
    let mut c = e
        .command(&["analyze", "widget", "--problem", P])
        .spawn()
        .unwrap();
    wait_for("agent 启动", || e.dir.join("started").exists());
    assert!(Command::new("kill")
        .args(["-INT", &c.id().to_string()])
        .status()
        .unwrap()
        .success());
    assert_eq!(c.wait().unwrap().code(), Some(130));

    // 时限为 0 时会在启动后立即终止；忽略 TERM 的 agent 给它留出启动子进程的时间。
    let t = env();
    t.agent_with("L1", "L1", &format!("trap '' TERM; {SPAWN_CHILD}"));
    let script = t.dir.join("agent.sh");
    t.edit(
        &script,
        "cat > prompt.txt\n",
        "trap '' TERM\ncat > prompt.txt\n",
    );
    t.ok(&["add", "acme/widget"]);
    let cfg = t.home().join("config.yaml");
    t.edit(
        &cfg,
        "  retry_wait_seconds: 0\n",
        "  retry_wait_seconds: 0\n  timeout_minutes: 0\n",
    );
    assert!(t
        .fail(&["analyze", "widget", "--problem", P])
        .contains("已终止"));

    thread::sleep(std::time::Duration::from_millis(3500));
    assert!(!e.dir.join("late").exists(), "Ctrl-C 后子进程还在运行");
    assert!(!t.dir.join("late").exists(), "超时后子进程还在运行");
}

#[test]
fn interrupted_first_run_is_completed_later() {
    let e = env();
    fs::create_dir_all(e.home().join("knowledge/projects")).unwrap();
    assert!(e.ok(&["check"]).contains("34 条记录，0 处问题"));
    assert_eq!(e.json(&["list", "--json"]).as_array().unwrap().len(), 3);
}

#[test]
fn mcp_stdio_queries_and_resources() {
    e_mcp_helper();
}

fn e_mcp_helper() {
    let e = env();
    e.ok(&["init"]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_uh"))
        .arg("mcp")
        .env("HOME", e.dir.join("user"))
        .env("UNDERS_HOME", e.home())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let reqs = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"uh_domains","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"uh_search","arguments":{"query":"step-budget","kind":"pattern"}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"uh_show","arguments":{"id":"step-budget"}}}),
        json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"uh_list","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"uh_guide","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":8,"method":"resources/list"}),
        json!({"jsonrpc":"2.0","id":9,"method":"resources/read","params":{"uri":"uh://guide"}}),
        json!({"jsonrpc":"2.0","id":10,"method":"resources/read","params":{"uri":"uh://record/pattern/step-budget"}}),
        json!({"jsonrpc":"2.0","id":11,"method":"resources/read","params":{"uri":"uh://record/../../etc/passwd"}}),
    ];
    {
        let mut stdin = child.stdin.take().unwrap();
        for r in &reqs {
            writeln!(stdin, "{r}").unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let lines: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    // 通知没有响应，所以共 11 条响应。
    assert_eq!(lines.len(), 11);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "underhoods");
    assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 6);
    assert_eq!(lines[2]["result"]["isError"], false);
    assert!(lines[3]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("step-budget"));
    assert_eq!(lines[4]["result"]["isError"], false);
    assert_eq!(lines[5]["result"]["isError"], false);
    assert_eq!(lines[6]["result"]["isError"], false);
    assert_eq!(lines[7]["result"]["resources"].as_array().unwrap().len(), 7);
    assert!(lines[8]["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("underhoods"));
    assert!(lines[9]["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("step-budget"));
    assert!(lines[10]["error"].is_object());
}

#[test]
fn mcp_config_print_and_install() {
    let e = env();
    e.ok(&["init"]);
    let printed = e.json(&["mcp", "--print-config"]);
    assert_eq!(printed["mcpServers"]["underhoods"]["args"], json!(["mcp"]));
    assert_eq!(
        printed["mcpServers"]["underhoods"]["env"]["UNDERHOODS_HOME"],
        json!(e.home().to_string_lossy())
    );

    fs::create_dir_all(e.dir.join("user/.claude")).unwrap();
    fs::create_dir_all(e.dir.join("user/.codex")).unwrap();
    fs::create_dir_all(e.dir.join("user/.pi")).unwrap();
    fs::write(
        e.dir.join("user/.claude.json"),
        r#"{"mcpServers":{"other":{"command":"x"}}}"#,
    )
    .unwrap();
    fs::write(
        e.dir.join("user/.codex/config.toml"),
        "model = \"o3\"\n",
    )
    .unwrap();

    e.ok(&["mcp", "--install"]);
    let claude_cfg: Value =
        serde_json::from_str(&fs::read_to_string(e.dir.join("user/.claude.json")).unwrap())
            .unwrap();
    assert_eq!(claude_cfg["mcpServers"]["other"]["command"], "x");
    assert_eq!(claude_cfg["mcpServers"]["underhoods"]["args"], json!(["mcp"]));
    assert!(e.dir.join("user/.claude.json.bak").is_file());

    let codex_cfg = fs::read_to_string(e.dir.join("user/.codex/config.toml")).unwrap();
    assert!(codex_cfg.contains("model = \"o3\""));
    assert!(codex_cfg.contains("[mcp_servers.underhoods]"));
    assert!(e.dir.join("user/.codex/config.toml.bak").is_file());
    let pi_cfg: Value =
        serde_json::from_str(&fs::read_to_string(e.dir.join("user/.pi/agent/mcp.json")).unwrap())
            .unwrap();
    assert_eq!(pi_cfg["mcpServers"]["underhoods"]["args"], json!(["mcp"]));
    assert!(!e.dir.join("user/.cursor/mcp.json").exists());
}

#[test]
fn setup_doctor_guide_and_json_outputs() {
    let e = env();
    fs::create_dir_all(e.dir.join("user/.claude")).unwrap();
    // 默认 setup 只装 skill，不修改 MCP 配置。
    e.ok(&["setup"]);
    assert!(e.dir.join("user/.agents/skills/underhoods/SKILL.md").is_file());
    assert!(e.dir.join("user/.claude/skills/underhoods/SKILL.md").exists());
    assert!(!e.dir.join("user/.claude.json").exists());

    // 显式传入 --mcp 时才写入 MCP 配置。
    e.ok(&["setup", "--mcp"]);
    assert!(e.dir.join("user/.claude.json").is_file());

    let guide = e.json(&["guide", "--json"]);
    assert_eq!(guide["name"], "underhoods");
    assert_eq!(guide["bin"], "uh");
    assert_eq!(guide["mcp"]["mode"], "read-only");

    let domains = e.json(&["domains", "--json"]);
    assert!(domains.as_array().unwrap().iter().any(|d| d["id"] == "ai-agent"));

    let check = e.json(&["check", "--json"]);
    assert_eq!(check["errors"].as_array().unwrap().len(), 0);
    assert_eq!(check["records"], 34);

    let doctor = e.json(&["doctor", "--json"]);
    assert_eq!(doctor["home"]["ok"], true);
    assert!(doctor["skills"].as_array().unwrap().iter().any(|s| s["target"] == "agents" && s["installed"] == true));
    assert!(doctor["mcp"].as_array().unwrap().iter().any(|m| m["target"] == "claude" && m["configured"] == true));
}

#[test]
fn agent_custom_prompt_file_and_codex_usage() {
    let e = env();
    e.ok(&["add", "acme/widget"]);
    let script = e.dir.join("custom-agent.sh");
    fs::write(
        &script,
        r##"#!/bin/sh
PROMPT_FILE="$1"
REPO="$2"
test -f "$PROMPT_FILE" || exit 5
echo '{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":20,"output_tokens":30}}'
c=$(git -C "$REPO" rev-parse HEAD)
r=$(sed -n 's/^仓库：//p' "$PROMPT_FILE")
mkdir -p out/projects out/decisions
cat > out/projects/widget.md <<X
---
type: project
id: widget
protocol_version: "0.1.0"
name: Widget
repo: $r
commit: "$c"
analyzed_on: "2026-01-01"
lineage: widget
depth: partial
scope: {included: [a], excluded: []}
metaphor: m
concepts: [{name: n, meaning: m}]
invariants: [{rule: r, evidence: [e1]}]
control: {framework: a, developer: b, model: c}
non_goals: []
breakdowns: []
evidence:
  - {id: e1, level: code, url: '$r/blob/$c/main.rs#L1', supports: s}
---

正文
X
cat > out/decisions/widget--control-loop-termination.md <<X
---
type: decision
id: widget--control-loop-termination
protocol_version: "0.1.0"
project: widget
problem: control-loop-termination
status: adopted
summary: ok
choices: [{facet: budget, pattern: step-budget, support: default, evidence: [e1]}]
rationale: {text: t, evidence: [e1]}
alternatives: []
benefits: []
costs: []
limitations: [{when: w, then: t, evidence: [e1]}]
evidence:
  - {id: e1, level: code, url: '$r/blob/$c/main.rs#L1', supports: s}
confidence: low
open_questions: []
---

正文
X
"##,
    )
    .unwrap();
    fs::write(
        e.home().join("config.yaml"),
        format!(
            "agent:\n  preset: custom\n  command: sh\n  prompt_via: file\n  args: ['{}', '{{prompt_file}}', '{{repo}}']\n",
            script.display()
        ),
    )
    .unwrap();
    e.ok(&["analyze", "widget", "--problem", P, "--no-review"]);
    assert_eq!(e.json(&["show", "widget", "--json"])["status"], "analyzed");
    let usage = e.json(&["usage", "--json"]);
    assert_eq!(usage[0]["input_tokens"], 120);
    assert_eq!(usage[0]["output_tokens"], 30);
}

#[test]
fn agent_command_and_cli_overrides() {
    let e = env();
    e.ok(&["init"]);
    let info = e.json(&["agent", "--json"]);
    assert!(info["presets"].as_array().unwrap().contains(&json!("pi")));

    e.ok(&["agent", "use", "pi", "--model", "anthropic/claude-sonnet-4"]);
    assert!(e.home().join("config.yaml.bak").is_file());
    let after_use = e.json(&["agent", "--json"]);
    assert_eq!(after_use["agent"]["preset"], "pi");
    assert_eq!(after_use["agent"]["model"], "anthropic/claude-sonnet-4");

    e.ok(&["agent", "reviewer", "codex", "--model", "o3"]);
    let after_rev = e.json(&["agent", "--json"]);
    assert_eq!(after_rev["agent"]["preset"], "pi");
    assert_eq!(after_rev["reviewer"]["preset"], "codex");
    assert_eq!(after_rev["reviewer"]["model"], "o3");

    e.ok(&["agent", "reviewer", "--clear"]);
    let after_clear = e.json(&["agent", "--json"]);
    assert_eq!(after_clear["agent"]["preset"], "pi");
    assert!(after_clear["reviewer"].is_null());

    // Invalid --agent flag fails cleanly before running.
    let err = e.fail(&["analyze", "widget", "--agent", "invalid", "--problem", P]);
    assert!(err.contains("Unknown agent preset: invalid"), "{err}");

    // Invalid UH_AGENT env var also fails cleanly when resolving effective config.
    let o = e
        .command(&["agent", "--json"])
        .env("UH_AGENT", "invalid")
        .output()
        .unwrap();
    assert!(!o.status.success());
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(stderr.contains("Unknown agent preset: invalid"), "{stderr}");
}

#[test]
fn background_analyze_and_jobs_management() {
    let e = env();
    e.ok(&["init"]);
    let started = e.ok(&["analyze", "--pending", "-b"]);
    assert!(started.contains("Started background job"), "{started}");

    // Wait briefly for detached child to finish and record exit code.
    let mut done_job = None;
    for _ in 0..50 {
        let jobs = e.json(&["jobs", "--json"]);
        if let Some(j) = jobs.as_array().and_then(|a| a.first()) {
            if j["status"] == "done" {
                done_job = Some(j.clone());
                break;
            }
        }
        thread::sleep(std::time::Duration::from_millis(100));
    }
    let j = done_job.expect("background job did not finish with status=done");
    let id = j["id"].as_str().unwrap();
    assert_eq!(j["exit_code"], 0);
    assert!(e.ok(&["jobs", "logs", id]).contains("没有待分析的项目"));
    assert!(e.ok(&["jobs", "clean"]).contains("Removed 1"));
    assert_eq!(e.json(&["jobs", "--json"]).as_array().unwrap().len(), 0);
}

#[test]
fn learn_section_and_analysis_levels() {
    let e = env();
    e.ok(&["init"]);
    e.ok(&["rebuild"]);
    assert!(e.home().join("knowledge/views/learn.md").is_file());

    let ov = e.json(&["learn", "--json"]);
    assert!(ov["projects"].as_array().unwrap().len() >= 3);
    assert!(!ov["patterns"].as_array().unwrap().is_empty());

    let proj = e.json(&["learn", "smolagents", "--json"]);
    assert_eq!(proj["kind"], "project");
    assert_eq!(proj["id"], "smolagents");
    assert!(!proj["decisions"].as_array().unwrap().is_empty());

    let pat = e.json(&["learn", "step-budget", "--json"]);
    assert_eq!(pat["kind"], "pattern");

    e.ok(&["agent", "level", "high"]);
    let info = e.json(&["agent", "--json"]);
    assert_eq!(info["agent"]["level"], "high");

    let dry = e.ok(&["analyze", "smolagents", "--dry-run", "--level", "xhigh"]);
    assert!(dry.contains("分析等级：xhigh"), "{dry}");
    assert!(dry.contains("## Learn"), "{dry}");

    let err = e.fail(&["analyze", "smolagents", "--dry-run", "--level", "invalid"]);
    assert!(err.contains("Unknown analysis level: invalid"), "{err}");
}
