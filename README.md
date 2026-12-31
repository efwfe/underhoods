<p align="center">
  <strong>English</strong> | <a href="README.zh-CN.md">简体中文</a> | <a href="README.ja.md">日本語</a> | <a href="README.ko.md">한국어</a>
</p>

# underhoods (`uh`)

Collect GitHub repositories, classify them into domains automatically, and analyze their design decisions with coding agents. Findings are stored as evidence-backed records for both human study and AI agent lookup.

## Install & Update

Prebuilt binaries are downloaded from GitHub Releases (`latest`) to `~/.local/bin/uh`, with a symlink `~/.local/bin/underhoods -> uh`. **Re-run the same command to update** without overwriting your knowledge base.

```bash
curl -fsSL https://raw.githubusercontent.com/efwfe/underhoods/main/scripts/install.sh | sh
```

Or install with Homebrew:

```bash
brew tap efwfe/underhoods https://github.com/efwfe/underhoods
brew install efwfe/underhoods/underhoods
uh setup
```

Other options:

```bash
./scripts/install.sh --prefix /usr/local  # Custom install prefix
./scripts/install.sh --version v0.2.0     # Pin a specific release
./scripts/install.sh --from-source        # Build locally with Rust (cargo install)
uh setup --mcp                            # Also register read-only MCP config for detected agents
uh agent                                  # Show current agent, reviewer, and detected CLIs
uh agent use pi                           # Switch default analysis agent (auto, claude, codex, gemini, opencode, pi)
uh agent use codex --model o3             # Switch default agent and model
uh agent level high                       # Set default analysis level (low, medium, high, xhigh)
uh agent reviewer claude                  # Use a separate agent for independent review (--clear to reset)
uh doctor --json                          # Check binary, data dir, skills, MCP, and backends
```

You can also override the backend or analysis depth for a single run without editing `config.yaml`:

```bash
uh analyze repo --agent pi --level xhigh
uh analyze repo --agent codex --model o3 -l low
UH_AGENT=pi UH_LEVEL=high uh analyze repo
```

Every record (`project`, `problem`, `decision`, `pattern`) includes a `## Learn` section with actionable takeaways, pitfalls, and verification checklists:

```bash
uh learn                                  # Overview of all Learn cards (supports --domain, --json)
uh learn <id>                             # Detailed Learn card for a project, problem, decision, or pattern
```

Run long-running commands (`add --analyze`, `analyze`, `review`, `synthesize`) detached in the background:

```bash
uh analyze repo -b                        # Start in background and return a job id immediately
uh jobs                                   # List background jobs and status
uh jobs logs <id> -f                      # Follow job output
uh jobs stop <id>                         # Stop a running job
uh jobs clean                             # Remove finished job records and logs
```

## Quick Start

```bash
uh add https://github.com/owner/repo         # Collect and classify
uh analyze repo                              # Analyze + independent review (top 3 domain problems)
uh add owner/repo --analyze                  # Collect and analyze in one step

uh add owner/a owner/b owner/c --analyze     # Collect and analyze multiple repos
uh analyze a b c --problem state-persistence # Compare repos on the same problem
uh analyze --pending -j 5                    # Analyze all pending repos (5 concurrent)
uh synthesize --pending                      # Merge duplicate patterns and update syntheses

uh list --domain ai-agent                    # Browse by domain (or --label for GitHub topic)
uh domains --json                            # Domain counts
uh search "checkpoint resume" --json         # Keyword search (--json for scripts/agents)
uh show repo                                 # Inspect a project, problem, decision, or pattern
uh guide --json                              # Self-discovery instructions for any agent
uh install-skill                             # Install cross-agent Skill
uh mcp                                       # Start read-only stdio MCP server
```

| Other Commands | Purpose |
|---|---|
| `domains [--json]` | Project counts per domain |
| `classify repo --set a,b` | Override domains manually (`--auto` restores auto-classification) |
| `update repo` | Refresh metadata & code; marks existing analysis `stale` if commit changed |
| `remove repo` | Remove repo entry & local clone, keeping knowledge records |
| `review repo` / `review --pending` | Independently review existing or unreviewed analyses |
| `synthesize <problem>` | Synthesize a specific problem across all its decisions |
| `lineage repo <lineage>` | Mark forked/successor repos as one lineage for consensus counts |
| `usage` | Summarize agent calls, tokens, and estimated cost by project |
| `check [--json]` / `rebuild` | Validate all records / recompute consensus, views, and index |
| `doctor [--json]` | Diagnose install, Skill, MCP, and agent backend status |
| `init --refresh` | Update protocol & method docs without touching your data |

## Using `uh` from Any Agent

- **CLI Self-Discovery**: Any agent with shell access can run `uh guide --json`, then query with `--json` via `search`, `show`, `list`, `domains`, and `check`.
- **Cross-Agent Skills**: Writes `~/.agents/skills/underhoods/SKILL.md` as the single source of truth (SSOT) and symlinks (copy fallback) into auto-detected agent directories: Claude Code, Codex, Cursor, Gemini CLI, OpenCode, Windsurf, and Pi (`~/.pi/agent/skills/underhoods/SKILL.md`). Standard repo skill also lives at [`skills/underhoods/SKILL.md`](skills/underhoods/SKILL.md).
  - `uh install-skill` — auto-detect and sync
  - `uh install-skill --target claude,pi,cursor` / `--target all`
  - `uh install-skill --dir /custom/skills` — custom agent directory
  - `uh install-skill --list` / `--uninstall`
- **Read-Only MCP Server**: `uh mcp` speaks stdio JSON-RPC 2.0 with read-only tools (`uh_search`, `uh_show`, `uh_list`, `uh_domains`, `uh_learn`, `uh_guide`) and resources (`uh://guide`, `uh://index`, `uh://views/*`, `uh://record/{kind}/{id}`).
  - `uh mcp --print-config` — print `mcpServers` JSON snippet
  - `uh mcp --install` — safely merge into detected agent configs (creates `.bak` backups); supports `--target claude,cursor,gemini,windsurf,codex,pi,all`

`uh setup` installs Skills by default and leaves MCP configs untouched unless you pass `--mcp` or run `uh mcp --install`.

## Data Directory

Stored as plain text in `~/.underhoods` (falls back to legacy `~/.unders` if it already exists; override with `UNDERHOODS_HOME` or `UNDERS_HOME`):

| Path | Contents |
|---|---|
| `AGENTS.md`, `index.json` | Agent entry guide and summary index |
| `registry/` | Repo metadata, topics, domains, pinned commit |
| `knowledge/` | Knowledge records (`views/` holds generated matrices & indexes) |
| `domains.yaml` | Domain classification rules (`uh classify --all` after editing) |
| `config.yaml` | Analysis & review agent config (`claude`, `codex`, `gemini`, `opencode`, `pi`, `custom`) |
| `usage.jsonl` | Per-call token & cost log |
| `protocol/`, `method/`, `templates/` | Schema, methodology, and record templates |
| `repos/`, `staging/`, `backup/`, `locks/` | Cloned repos, drafts, overwritten backups, write locks |

## Uninstall

```bash
uh install-skill --uninstall --target all   # Remove installed skills and symlinks
rm -f ~/.local/bin/uh ~/.local/bin/underhoods
```

If you ran `uh mcp --install` or `uh setup --mcp`, remove the `underhoods` entry from your agent's MCP config (`~/.claude.json`, `~/.cursor/mcp.json`, `~/.gemini/settings.json`, `~/.codeium/windsurf/mcp_config.json`, `~/.pi/agent/mcp.json`, or `[mcp_servers.underhoods]` in `~/.codex/config.toml`).

To also delete all local data and cloned repositories:

```bash
rm -rf ~/.underhoods
```

## Development

```bash
cargo test --bin uh   # Unit tests (offline, no real agent calls)
```

For full methodology and design record details, see [`protocol/SPEC.md`](protocol/SPEC.md) and the [简体中文](README.zh-CN.md) guide.
