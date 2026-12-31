//! 内置只读 MCP Server（stdio JSON-RPC 2.0）及多 Agent MCP 配置生成/合并安装。
use crate::{
    home::{valid_id, write_atomic, Home, KINDS},
    learn, search, setup,
};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::{
    env, fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};

const PROTOCOL_VERSION: &str = "2024-11-05";

struct McpTargetSpec {
    name: &'static str,
    detect_rel: &'static str,
    config_rel: &'static str,
    is_toml: bool,
}

const MCP_TARGETS: [McpTargetSpec; 6] = [
    McpTargetSpec {
        name: "claude",
        detect_rel: ".claude",
        config_rel: ".claude.json",
        is_toml: false,
    },
    McpTargetSpec {
        name: "cursor",
        detect_rel: ".cursor",
        config_rel: ".cursor/mcp.json",
        is_toml: false,
    },
    McpTargetSpec {
        name: "gemini",
        detect_rel: ".gemini",
        config_rel: ".gemini/settings.json",
        is_toml: false,
    },
    McpTargetSpec {
        name: "windsurf",
        detect_rel: ".codeium/windsurf",
        config_rel: ".codeium/windsurf/mcp_config.json",
        is_toml: false,
    },
    McpTargetSpec {
        name: "codex",
        detect_rel: ".codex",
        config_rel: ".codex/config.toml",
        is_toml: true,
    },
    McpTargetSpec {
        name: "pi",
        detect_rel: ".pi",
        config_rel: ".pi/agent/mcp.json",
        is_toml: false,
    },
];

#[derive(Serialize, Clone, Debug)]
pub struct McpStatus {
    pub target: String,
    pub detected: bool,
    pub configured: bool,
    pub path: PathBuf,
}

fn user_home() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os("HOME").context("没有设置 HOME")?))
}

fn server_command() -> String {
    env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "uh".into())
}

fn default_data_home() -> Option<PathBuf> {
    let user = PathBuf::from(env::var_os("HOME")?);
    let next = user.join(".underhoods");
    let legacy = user.join(".unders");
    Some(if !next.exists() && legacy.exists() {
        legacy
    } else {
        next
    })
}

fn server_entry_json(home: &Home) -> Value {
    let mut entry = json!({
        "command": server_command(),
        "args": ["mcp"],
    });
    if default_data_home().as_ref() != Some(&home.root) {
        entry["env"] = json!({
            "UNDERHOODS_HOME": home.root.to_string_lossy(),
        });
    }
    entry
}

pub fn print_config(home: &Home) -> Result<String> {
    let v = json!({
        "mcpServers": {
            "underhoods": server_entry_json(home),
        }
    });
    Ok(serde_json::to_string_pretty(&v)?)
}

fn merge_json_config(existing: &str, entry: Value) -> Result<String> {
    let mut root: Value = if existing.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(existing).context("现有 MCP 配置文件不是有效的 JSON")?
    };
    let obj = root
        .as_object_mut()
        .context("现有 MCP 配置文件顶层必须是 JSON 对象")?;
    let servers = obj
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Map::new()));
    let servers_obj = servers
        .as_object_mut()
        .context("现有配置中的 mcpServers 必须是 JSON 对象")?;
    servers_obj.insert("underhoods".into(), entry);
    Ok(format!("{}\n", serde_json::to_string_pretty(&root)?))
}

fn merge_toml_config(existing: &str, command: &str, data_home: Option<&str>) -> String {
    let mut lines = vec![
        "[mcp_servers.underhoods]".to_string(),
        format!("command = {}", serde_json::to_string(command).unwrap()),
        "args = [\"mcp\"]".to_string(),
    ];
    if let Some(h) = data_home {
        lines.push(format!(
            "env = {{ UNDERHOODS_HOME = {} }}",
            serde_json::to_string(h).unwrap()
        ));
    }
    let block = lines.join("\n");

    // 移除旧的 [mcp_servers.underhoods] 及其子表，保留其余全部内容。
    let mut kept: Vec<&str> = vec![];
    let mut skipping = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let hdr = trimmed.trim_start_matches('[').trim_end_matches(']').trim();
            if hdr == "mcp_servers.underhoods" || hdr.starts_with("mcp_servers.underhoods.") {
                skipping = true;
                continue;
            }
            skipping = false;
        }
        if !skipping {
            kept.push(line);
        }
    }
    let mut out = kept.join("\n");
    out = out.trim_end().to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(&block);
    out.push('\n');
    out
}

fn backup_if_exists(path: &Path) -> Result<()> {
    if path.is_file() {
        let bak = PathBuf::from(format!("{}.bak", path.display()));
        fs::copy(path, &bak).with_context(|| format!("备份失败：{}", bak.display()))?;
    }
    Ok(())
}

pub fn install_config(home: &Home, targets: &[String]) -> Result<Vec<PathBuf>> {
    for t in targets {
        if t != "all" && !MCP_TARGETS.iter().any(|x| x.name == t) {
            let names: Vec<_> = MCP_TARGETS.iter().map(|x| x.name).collect();
            bail!("未知的 MCP 目标：{t}。可选：all、{}", names.join("、"));
        }
    }
    let base = user_home()?;
    let auto_mode = targets.is_empty();
    let want_all = targets.iter().any(|t| t == "all");
    let entry = server_entry_json(home);
    let custom_home = if default_data_home().as_ref() != Some(&home.root) {
        Some(home.root.to_string_lossy().into_owned())
    } else {
        None
    };
    let cmd = server_command();
    let mut updated = vec![];

    for spec in &MCP_TARGETS {
        let selected = if auto_mode {
            base.join(spec.detect_rel).is_dir()
        } else {
            want_all || targets.iter().any(|t| t == spec.name)
        };
        if !selected {
            continue;
        }
        let path = base.join(spec.config_rel);
        let existing = fs::read_to_string(&path).unwrap_or_default();
        backup_if_exists(&path)?;
        let next = if spec.is_toml {
            merge_toml_config(&existing, &cmd, custom_home.as_deref())
        } else {
            merge_json_config(&existing, entry.clone())?
        };
        write_atomic(&path, &next)?;
        updated.push(path);
    }
    Ok(updated)
}

pub fn status() -> Result<Vec<McpStatus>> {
    let base = user_home()?;
    let mut out = vec![];
    for spec in &MCP_TARGETS {
        let path = base.join(spec.config_rel);
        let detected = base.join(spec.detect_rel).is_dir();
        let configured = fs::read_to_string(&path)
            .ok()
            .map(|text| {
                if spec.is_toml {
                    text.contains("[mcp_servers.underhoods]")
                } else {
                    serde_json::from_str::<Value>(&text)
                        .ok()
                        .and_then(|v| v.pointer("/mcpServers/underhoods").cloned())
                        .is_some()
                }
            })
            .unwrap_or(false);
        out.push(McpStatus {
            target: spec.name.into(),
            detected,
            configured,
            path,
        });
    }
    Ok(out)
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "uh_search",
            "description": "Search the open-source design knowledge base by keywords (problems, patterns, decisions, projects).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Space-separated search keywords" },
                    "kind": { "type": "string", "enum": ["project", "problem", "decision", "pattern"], "description": "Optional record type filter" },
                    "domain": { "type": "string", "description": "Optional domain id filter" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Max results (default 10)" }
                },
                "required": ["query"]
            }
        },
        {
            "name": "uh_show",
            "description": "Show the full knowledge record for a project, problem, decision, or pattern.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Record id, owner/repo, or GitHub URL" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "uh_list",
            "description": "List collected projects with their analysis and review status.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "domain": { "type": "string", "description": "Optional domain filter" },
                    "label": { "type": "string", "description": "Optional GitHub topic filter" }
                }
            }
        },
        {
            "name": "uh_domains",
            "description": "List all domains and their project counts.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "uh_learn",
            "description": "Return the Learn card for a project, problem, decision, or pattern (or an overview when id is omitted).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Optional record id, owner/repo, or GitHub URL" },
                    "domain": { "type": "string", "description": "Optional domain filter for overview mode" }
                }
            }
        },
        {
            "name": "uh_guide",
            "description": "Return underhoods (uh) usage guide, data directory path, and recommended query workflow.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }
    ])
}

fn call_tool(home: &Home, name: &str, args: &Value) -> Result<String> {
    let val = match name {
        "uh_search" => {
            let query = args["query"]
                .as_str()
                .context("Missing required parameter: query")?;
            let kind = args["kind"].as_str();
            let domain = args["domain"].as_str();
            let limit = args["limit"].as_u64().unwrap_or(10) as usize;
            Value::Array(search::run(home, query, kind, domain, limit)?)
        }
        "uh_show" => {
            let id = args["id"].as_str().context("Missing required parameter: id")?;
            crate::show_data(home, id)?
        }
        "uh_list" => {
            let domain = args["domain"].as_str();
            let label = args["label"].as_str();
            Value::Array(crate::list_data(home, domain, label)?)
        }
        "uh_domains" => Value::Array(crate::domains_data(home)?),
        "uh_learn" => match args["id"].as_str() {
            Some(id) => learn::card(home, id)?,
            None => learn::overview(home, args["domain"].as_str())?,
        },
        "uh_guide" => setup::guide_data(home)?,
        _ => bail!("Unknown tool: {name}"),
    };
    Ok(serde_json::to_string_pretty(&val)?)
}

fn resource_list() -> Value {
    json!([
        {
            "uri": "uh://guide",
            "name": "underhoods guide",
            "description": "Knowledge base usage guide (AGENTS.md)",
            "mimeType": "text/markdown"
        },
        {
            "uri": "uh://index",
            "name": "underhoods index",
            "description": "Summary index of all knowledge records (index.json)",
            "mimeType": "application/json"
        },
        {
            "uri": "uh://views/comparison",
            "name": "comparison view",
            "description": "Cross-project design comparison matrix",
            "mimeType": "text/markdown"
        },
        {
            "uri": "uh://views/pattern-index",
            "name": "pattern index",
            "description": "Reusable pattern index view",
            "mimeType": "text/markdown"
        },
        {
            "uri": "uh://views/limitations",
            "name": "limitations view",
            "description": "Known limitations summary",
            "mimeType": "text/markdown"
        },
        {
            "uri": "uh://views/domains",
            "name": "domains view",
            "description": "Domain-grouped overview",
            "mimeType": "text/markdown"
        },
        {
            "uri": "uh://views/learn",
            "name": "learn view",
            "description": "Aggregated Learn cards across all projects, problems, decisions, and patterns",
            "mimeType": "text/markdown"
        }
    ])
}

fn read_resource(home: &Home, uri: &str) -> Result<(&'static str, String)> {
    match uri {
        "uh://guide" => Ok((
            "text/markdown",
            fs::read_to_string(home.root.join("AGENTS.md"))?,
        )),
        "uh://index" => Ok((
            "application/json",
            fs::read_to_string(home.root.join("index.json"))?,
        )),
        "uh://views/comparison"
        | "uh://views/pattern-index"
        | "uh://views/limitations"
        | "uh://views/domains"
        | "uh://views/learn" => {
            let name = uri.trim_start_matches("uh://views/");
            let path = home.knowledge().join("views").join(format!("{name}.md"));
            Ok(("text/markdown", fs::read_to_string(path)?))
        }
        _ => {
            let rest = uri
                .strip_prefix("uh://record/")
                .with_context(|| format!("Unsupported resource URI: {uri}"))?;
            let (kind, id) = rest
                .split_once('/')
                .with_context(|| format!("Invalid record URI: {uri}"))?;
            if !KINDS.contains(&kind) || !valid_id(id) {
                bail!("Invalid record kind or id: {uri}");
            }
            let path = home.knowledge().join(format!("{kind}s")).join(format!("{id}.md"));
            if !path.is_file() {
                bail!("Record not found: {uri}");
            }
            Ok(("text/markdown", fs::read_to_string(path)?))
        }
    }
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn rpc_err(id: Value, code: i32, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

/// 处理单条 JSON-RPC 请求；通知类消息返回 `None`。
pub fn handle_message(home: &Home, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg["method"].as_str().unwrap_or("");
    let Some(id) = id else {
        // 通知消息（如 notifications/initialized），不回复。
        return None;
    };
    let params = &msg["params"];
    let resp = match method {
        "initialize" => {
            let ver = params["protocolVersion"]
                .as_str()
                .unwrap_or(PROTOCOL_VERSION);
            rpc_ok(
                id,
                json!({
                    "protocolVersion": ver,
                    "capabilities": {
                        "tools": {},
                        "resources": {}
                    },
                    "serverInfo": {
                        "name": "underhoods",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )
        }
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => rpc_ok(id, json!({"tools": tool_definitions()})),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let args = &params["arguments"];
            match call_tool(home, name, args) {
                Ok(text) => rpc_ok(
                    id,
                    json!({
                        "content": [{"type": "text", "text": text}],
                        "isError": false
                    }),
                ),
                Err(e) => rpc_ok(
                    id,
                    json!({
                        "content": [{"type": "text", "text": format!("{e:#}")}],
                        "isError": true
                    }),
                ),
            }
        }
        "resources/list" => rpc_ok(id, json!({"resources": resource_list()})),
        "resources/templates/list" => rpc_ok(
            id,
            json!({
                "resourceTemplates": [{
                    "uriTemplate": "uh://record/{kind}/{id}",
                    "name": "knowledge record",
                    "description": "Read a raw project/problem/decision/pattern record",
                    "mimeType": "text/markdown"
                }]
            }),
        ),
        "resources/read" => {
            let uri = params["uri"].as_str().unwrap_or("");
            match read_resource(home, uri) {
                Ok((mime, text)) => rpc_ok(
                    id,
                    json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": mime,
                            "text": text
                        }]
                    }),
                ),
                Err(e) => rpc_err(id, -32002, format!("{e:#}")),
            }
        }
        _ => rpc_err(id, -32601, format!("Method not found: {method}")),
    };
    Some(resp)
}

/// 启动 stdio MCP Server，直到 stdin 关闭。
pub fn serve(home: &Home) -> Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(trimmed) {
            Ok(msg) => handle_message(home, &msg),
            Err(e) => Some(rpc_err(Value::Null, -32700, format!("Parse error: {e}"))),
        };
        if let Some(v) = resp {
            serde_json::to_writer(&mut out, &v)?;
            out.write_all(b"\n")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_json_without_losing_other_servers() {
        let existing = r#"{"theme":"dark","mcpServers":{"other":{"command":"foo"}}}"#;
        let out = merge_json_config(existing, json!({"command": "uh", "args": ["mcp"]})).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "foo");
        assert_eq!(v["mcpServers"]["underhoods"]["command"], "uh");
    }

    #[test]
    fn merges_toml_and_replaces_existing_unders_block() {
        let existing = "model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"x\"\n\n[mcp_servers.underhoods]\ncommand = \"old\"\nargs = [\"old\"]\n\n[notice]\nok = true\n";
        let out = merge_toml_config(existing, "/usr/local/bin/uh", Some("/data/.underhoods"));
        assert!(out.contains("model = \"o3\""));
        assert!(out.contains("[mcp_servers.other]"));
        assert!(out.contains("[notice]"));
        assert!(!out.contains("command = \"old\""));
        assert!(out.contains("command = \"/usr/local/bin/uh\""));
        assert!(out.contains("UNDERHOODS_HOME = \"/data/.underhoods\""));
    }

    #[test]
    fn rejects_path_traversal_in_resource_uri() {
        let tmp = env::temp_dir().join(format!("uh-mcp-test-{}", std::process::id()));
        let home = Home { root: tmp };
        assert!(read_resource(&home, "uh://record/../../etc/passwd").is_err());
        assert!(read_resource(&home, "uh://record/project/bad/id").is_err());
        assert!(read_resource(&home, "uh://record/unknown/foo").is_err());
    }
}
