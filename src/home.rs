//! 数据目录 `~/.underhoods` 的布局、初始化与文件读写。
use anyhow::{bail, Context, Result};
use include_dir::{include_dir, Dir};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

static PROTOCOL: Dir = include_dir!("$CARGO_MANIFEST_DIR/protocol");
static METHOD: Dir = include_dir!("$CARGO_MANIFEST_DIR/method");
static TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/templates");
static KNOWLEDGE: Dir = include_dir!("$CARGO_MANIFEST_DIR/knowledge");
static REGISTRY: Dir = include_dir!("$CARGO_MANIFEST_DIR/assets/registry");
const DOMAINS: &str = include_str!("../assets/domains.yaml");
const AGENTS: &str = include_str!("../assets/AGENTS.md");
const CONFIG: &str = include_str!("../assets/config.yaml");

pub const KINDS: [&str; 4] = ["project", "problem", "decision", "pattern"];

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Config {
    pub agent: AgentConfig,
    /// 复核用的 agent，默认与 agent 相同。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<AgentConfig>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AgentConfig {
    /// 预设名：claude | codex | gemini | opencode | pi | custom。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// 提示词传入方式：stdin（默认）| arg | file。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_via: Option<String>,
    /// 分析等级：low | medium | high | xhigh。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env_remove: Vec<String>,
    #[serde(default = "timeout")]
    pub timeout_minutes: u64,
    #[serde(default = "retries")]
    pub retries: u32,
    #[serde(default = "retry_wait")]
    pub retry_wait_seconds: u64,
}
fn timeout() -> u64 {
    60
}
fn retries() -> u32 {
    2
}
fn retry_wait() -> u64 {
    30
}

/// 一个已收集的项目。
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub repo: String,
    pub description: String,
    pub language: String,
    pub license: String,
    pub stars: u64,
    pub archived: bool,
    pub topics: Vec<String>,
    /// 按匹配程度排序，第一个是主领域。
    pub domains: Vec<String>,
    /// 用户手动指定过领域，自动分类不再覆盖。
    #[serde(default)]
    pub manual_domains: bool,
    /// 用户用 `uh lineage` 指定的谱系，重新分析时不会被覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineage: Option<String>,
    /// fork 的最初来源，`owner/repo`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub commit: String,
    pub added_on: String,
    pub updated_on: String,
}

impl Entry {
    pub fn full_name(&self) -> &str {
        self.repo.trim_start_matches("https://github.com/")
    }
}

pub struct Home {
    pub root: PathBuf,
}

/// 一条知识记录：frontmatter 与正文。
#[derive(Clone)]
pub struct Record {
    pub kind: String,
    pub path: PathBuf,
    pub data: Value,
    pub body: String,
}

impl Record {
    pub fn id(&self) -> &str {
        self.str("id")
    }
    pub fn str(&self, key: &str) -> &str {
        self.data[key].as_str().unwrap_or("")
    }
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// 先写临时文件再改名，避免中断时留下半个文件。
pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&tmp, text).with_context(|| format!("写入失败：{}", path.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("写入失败：{}", path.display()))
}

pub fn read_yaml(path: &Path) -> Result<Value> {
    let text = fs::read_to_string(path).with_context(|| format!("无法读取 {}", path.display()))?;
    serde_yaml_ng::from_str(&text).with_context(|| format!("YAML 格式错误：{}", path.display()))
}

/// 拆成 frontmatter 与正文，换行统一为 LF。
pub fn split(text: &str) -> Result<(String, String)> {
    let text = text.replace("\r\n", "\n");
    let (front, body) = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .context("缺少 frontmatter")?;
    Ok((front.into(), body.into()))
}

pub fn parse_record(kind: &str, path: &Path) -> Result<Record> {
    let text = fs::read_to_string(path).with_context(|| format!("无法读取 {}", path.display()))?;
    let (front, body) = split(&text).with_context(|| path.display().to_string())?;
    let data = serde_yaml_ng::from_str(&front)
        .with_context(|| format!("frontmatter 格式错误：{}", path.display()))?;
    Ok(Record {
        kind: kind.into(),
        path: path.into(),
        data,
        body: body.trim().into(),
    })
}

/// 读取 `<base>/{projects,problems,decisions,patterns}/*.md`，按 id 排序。
pub fn load_records(base: &Path) -> Result<Vec<Record>> {
    let mut out = vec![];
    for kind in KINDS {
        let dir = base.join(format!("{kind}s"));
        if !dir.is_dir() {
            continue;
        }
        let mut paths: Vec<_> = fs::read_dir(&dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect();
        paths.sort();
        for p in paths {
            out.push(parse_record(kind, &p)?);
        }
    }
    Ok(out)
}

fn extract(dir: &Dir, to: &Path, overwrite: bool, skip: &str) -> Result<()> {
    for f in dir.files() {
        let target = to.join(f.path());
        if !skip.is_empty() && f.path().starts_with(skip) {
            continue;
        }
        if overwrite || !target.exists() {
            let text = f.contents_utf8().context("内置文件不是 UTF-8")?;
            write_atomic(&target, text)?;
        }
    }
    for d in dir.dirs() {
        extract(d, to, overwrite, skip)?;
    }
    Ok(())
}

impl Home {
    fn lock_file(&self, name: &str) -> Result<fs::File> {
        let dir = self.root.join("locks");
        fs::create_dir_all(&dir)?;
        Ok(fs::File::create(dir.join(name))?)
    }

    /// 独占知识库的写入，跨线程和进程有效，返回值释放时解锁。不可重入。
    pub fn lock(&self) -> Result<fs::File> {
        let f = self.lock_file("library")?;
        f.lock().context("无法锁定知识库")?;
        Ok(f)
    }

    /// 独占一个项目的代码和草稿；被占用时立即报错。
    pub fn lock_project(&self, id: &str) -> Result<fs::File> {
        self.lock_item("project", id)
    }

    pub fn lock_item(&self, kind: &str, id: &str) -> Result<fs::File> {
        if !valid_id(id) {
            bail!("id 不合法：{id}");
        }
        let f = self.lock_file(&format!("{kind}-{id}"))?;
        if f.try_lock().is_err() {
            bail!("{id} 正在被另一个 uh 任务使用");
        }
        Ok(f)
    }

    /// 打开数据目录；首次使用时自动创建。
    pub fn open() -> Result<Home> {
        let root = match env::var_os("UNDERHOODS_HOME").or_else(|| env::var_os("UNDERS_HOME")) {
            Some(p) if !p.is_empty() => PathBuf::from(p),
            _ => {
                let user = PathBuf::from(env::var_os("HOME").context("没有设置 HOME")?);
                let next = user.join(".underhoods");
                let legacy = user.join(".unders");
                if !next.exists() && legacy.exists() {
                    legacy
                } else {
                    next
                }
            }
        };
        if !root.is_absolute() {
            bail!("UNDERHOODS_HOME 必须是绝对路径");
        }
        let home = Home { root };
        if !home.root.join("config.yaml").exists() {
            let _lock = home.lock()?;
            home.init(false)?;
            eprintln!("已创建数据目录 {}", home.root.display());
        }
        Ok(home)
    }

    /// 写入缺少的文件。`refresh` 时覆盖协议与方法文档，但从不覆盖用户数据。
    pub fn init(&self, refresh: bool) -> Result<()> {
        extract(&PROTOCOL, &self.root.join("protocol"), refresh, "vocab")?;
        extract(&PROTOCOL, &self.root.join("protocol"), false, "")?;
        extract(&METHOD, &self.root.join("method"), refresh, "")?;
        extract(&TEMPLATES, &self.root.join("templates"), refresh, "")?;
        // 种子知识只在首次初始化时写入，免得把用户删掉的记录又带回来。
        // config.yaml 最后才写：没有它说明上次初始化中断过，要把缺的补齐。
        if !self.root.join("config.yaml").exists() || !self.root.join("knowledge").exists() {
            extract(&REGISTRY, &self.root.join("registry"), false, "")?;
            extract(&KNOWLEDGE, &self.root.join("knowledge"), false, "")?;
        }
        for d in ["registry", "repos", "staging"] {
            fs::create_dir_all(self.root.join(d))?;
        }
        for (name, text, over) in [
            ("domains.yaml", DOMAINS, false),
            ("AGENTS.md", AGENTS, refresh),
        ] {
            let p = self.root.join(name);
            if over || !p.exists() {
                write_atomic(&p, text)?;
            }
        }
        // 最后写入：它的存在表示初始化已完成。
        // 首次初始化时若 claude 不可用，自动选用 PATH 中已安装的首个内置 agent。
        let cfg_path = self.root.join("config.yaml");
        if !cfg_path.exists() {
            let found = crate::agent::detect_available();
            let text = if found.contains(&"claude") || found.is_empty() {
                CONFIG.to_string()
            } else {
                crate::agent::preset_yaml(found[0])?
            };
            write_atomic(&cfg_path, &text)?;
        }
        Ok(())
    }

    pub fn config(&self) -> Result<Config> {
        Ok(serde_json::from_value(read_yaml(
            &self.root.join("config.yaml"),
        )?)?)
    }
    pub fn knowledge(&self) -> PathBuf {
        self.root.join("knowledge")
    }
    pub fn clone_dir(&self, id: &str) -> PathBuf {
        self.root.join("repos").join(id)
    }
    fn entry_path(&self, id: &str) -> PathBuf {
        self.root.join("registry").join(format!("{id}.yaml"))
    }
    pub fn records(&self) -> Result<Vec<Record>> {
        load_records(&self.knowledge())
    }

    pub fn entries(&self) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = vec![];
        for e in fs::read_dir(self.root.join("registry"))? {
            let p = e?.path();
            if p.extension().is_some_and(|x| x == "yaml") {
                out.push(
                    serde_json::from_value(read_yaml(&p)?)
                        .with_context(|| format!("登记文件格式错误：{}", p.display()))?,
                );
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// 按 id、`owner/repo` 或 URL 查找。
    pub fn find(&self, key: &str) -> Result<Entry> {
        let name = crate::github::parse(key).ok();
        self.entries()?
            .into_iter()
            .find(|e| {
                e.id == key
                    || name
                        .as_ref()
                        .is_some_and(|n| n.eq_ignore_ascii_case(e.full_name()))
            })
            .with_context(|| format!("没有收集过 {key}。先执行：uh add <GitHub 地址>"))
    }

    pub fn save(&self, e: &Entry) -> Result<()> {
        if !valid_id(&e.id) {
            bail!("项目 id 不合法：{}", e.id);
        }
        write_atomic(&self.entry_path(&e.id), &serde_yaml_ng::to_string(e)?)
    }

    pub fn forget(&self, id: &str) -> Result<()> {
        if !valid_id(id) {
            bail!("项目 id 不合法：{id}");
        }
        fs::remove_file(self.entry_path(id))?;
        let dir = self.clone_dir(id);
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        Ok(())
    }
}
