<p align="center">
  <a href="README.md">English</a> | <strong>简体中文</strong> | <a href="README.ja.md">日本語</a> | <a href="README.ko.md">한국어</a>
</p>

# underhoods (`uh`)

收集 GitHub 项目，自动归入领域，再用 agent 分析它们的设计。结果存成有出处的知识记录，供你学习，也供其他 agent 查询。

## 架构设计

```mermaid
flowchart LR
    subgraph Collect["1. 收集与分类"]
        GH["GitHub 仓库"] --> ADD["uh add"]
        ADD --> REG["registry/ + repos/"]
    end

    subgraph Analyze["2. 分析、复核与综合"]
        REG --> RUN["uh analyze (-l low/medium/high/xhigh, -b)"]
        RUN --> AGT["可插拔 Agent (Claude / Codex / Gemini / OpenCode / Pi)"]
        AGT --> CHK["代码证据校验 + 独立复核"]
        CHK --> SYN["uh synthesize"]
        SYN --> KB["knowledge/ (project, problem, decision, pattern + Learn)"]
        KB --> VIEW["views/ (comparison, learn, patterns) + index.json"]
    end

    subgraph Consume["3. 多端消费"]
        VIEW --> CLI["CLI (uh search / show / learn / guide --json)"]
        VIEW --> SKL["跨 Agent Skill (~/.agents/skills/underhoods)"]
        VIEW --> MCP["只读 MCP (uh mcp)"]
    end
```

## 使用场景（Use Cases）

### 1. 做架构决策前先查成熟开源方案与代价

```bash
uh search "中断 恢复" --json                    # 查找相关问题与可复用模式
uh learn step-budget                           # 查看可落地的 Learn 卡片与检查清单
uh show smolagents--control-loop-termination   # 阅读带源码行号证据的局限分析
```

### 2. 用指定 Agent 和深度在后台分析新项目

```bash
uh agent use pi                                         # 切换默认后端（auto/claude/codex/gemini/opencode/pi）
uh add https://github.com/poteto/noodle --analyze -l high -b
uh jobs logs <id> -f                                    # 实时跟踪后台分析日志
uh learn noodle                                         # 阅读生成的 Learn 卡片
```

### 3. 横向对比多个项目的同一问题并综合共识

```bash
uh add owner/a owner/b owner/c
uh analyze a b c --problem state-persistence -j 3 --synthesize
cat ~/.underhoods/knowledge/views/comparison.md         # 查看跨项目对比矩阵
```

### 4. 让本机任意 Agent 自动共享本地知识库

```bash
uh setup                 # 分发 Skill 到 Claude / Codex / Cursor / Gemini / OpenCode / Windsurf / Pi
uh mcp --install         # 可选：写入只读 MCP 配置（自动生成 .bak 备份）
```

之后直接问任意 agent：*“先查一下 underhoods 里开源 agent 框架是如何处理循环终止和断点恢复的，再设计我们的方案。”*

## 安装与接入

默认从 GitHub Releases 的 `latest` 下载预编译二进制并安装到 `~/.local/bin/uh`（同时创建别名软链 `underhoods -> uh`）；**重复执行同一条命令即可更新到最新版本**（不会覆盖你的知识库数据）。分析/复核（`analyze`/`review`/`synthesize`）支持任意 agent CLI，内置 `claude`、`codex`、`gemini`、`opencode`、`pi` 预设，也支持自定义命令。

```bash
curl -fsSL https://raw.githubusercontent.com/efwfe/underhoods/main/scripts/install.sh | sh
```

或使用 Homebrew 安装：

```bash
brew install efwfe/tap/underhoods
uh setup
```

其他安装方式：

```bash
./scripts/install.sh --prefix /usr/local  # 安装到自定义前缀
./scripts/install.sh --version v0.2.0     # 安装指定版本
./scripts/install.sh --from-source        # 从本地源码编译安装（需要 Rust 和 git）
# 或手动从源码安装：
cargo install --path . --root ~/.local    # 安装到 ~/.local/bin/uh
uh setup                                  # 初始化数据目录并分发跨 Agent Skill
```

`uh setup` 默认只安装跨 Agent Skill（不改动任何 agent 的 MCP 配置）。常用选项：

```bash
uh setup --mcp                            # 同时为已探测到的 agent 写入只读 MCP 配置
uh agent                                  # 查看当前分析/复核后端与 PATH 中可用的 agent CLI
uh agent use pi                           # 一键切换默认分析后端（auto/claude/codex/gemini/opencode/pi）
uh agent use codex --model o3             # 同时指定默认模型
uh agent level high                       # 设置默认分析等级（low / medium / high / xhigh）
uh agent reviewer claude                  # 单独设置独立复核后端（--clear 恢复复用默认后端）
uh doctor --json                          # 诊断二进制、数据目录、Skill、MCP 和后端状态
```

也可以在单次命令中临时覆盖后端与分析等级（不修改 `config.yaml`）：

```bash
uh analyze repo --agent pi --level xhigh
uh analyze repo --agent codex --model o3 -l low
UH_AGENT=pi UH_LEVEL=high uh analyze repo
```

每条记录（`project` / `problem` / `decision` / `pattern`）均包含 `## Learn` 学习板块（可借鉴设计、陷阱与验证清单），并自动汇总到 `knowledge/views/learn.md`。在终端中运行 `uh learn` 会启动交互式 TUI 阅读器（支持 `/` 搜索、`1-5` 分类切换、`m` 切换 Learn 卡片/全文、`f` 全屏、鼠标滚轮）：

```bash
uh learn                                  # 打开交互式 TUI 阅读器（支持 --domain）
uh learn <id>                             # 直接打开指定项目/问题/决策/模式的文档
uh learn <id> --plain                     # 纯文本输出（管道/非 TTY 下自动启用）
uh learn <id> --json                      # JSON 输出，供脚本和 agent 使用
```

长耗时任务（`add --analyze`、`analyze`、`review`、`synthesize`）支持后台运行：

```bash
uh analyze repo -b                        # 后台启动并立即返回 job id
uh jobs                                   # 查看后台任务列表与状态
uh jobs logs <id> -f                      # 实时查看日志
uh jobs stop <id>                         # 终止运行中的任务
uh jobs clean                             # 清理已结束的任务记录与日志
```

### 让任意 Agent 获取 underhoods

- **CLI 自发现**：任何能执行命令的 agent 都可先运行 `uh guide --json`，再使用 `search`、`show`、`list`、`domains`、`check` 的 `--json` 输出。
- **跨 Agent Skill**：以 `~/.agents/skills/underhoods/SKILL.md` 为单一真实来源（SSOT），自动探测并软链（不支持时复制）到本机已安装的 Claude Code、Codex、Cursor、Gemini CLI、OpenCode、Windsurf、Pi 目录。仓库内标准文件见 [`skills/underhoods/SKILL.md`](skills/underhoods/SKILL.md)。
  - `uh install-skill`：默认写入 SSOT 并同步已探测的 agent
  - `uh install-skill --target claude,pi,cursor` / `--target all`
  - `uh install-skill --dir /custom/skills`：安装到任意自定义 agent 目录
  - `uh install-skill --list` / `--uninstall`
- **只读 MCP Server**：`uh mcp` 提供 stdio JSON-RPC 2.0 服务，仅暴露只读查询工具（`uh_search`、`uh_show`、`uh_list`、`uh_domains`、`uh_learn`、`uh_guide`）和只读 Resources（`uh://guide`、`uh://index`、`uh://views/*`、`uh://record/{kind}/{id}`）。
  - `uh mcp --print-config`：打印标准 `mcpServers` JSON 配置片段
  - `uh mcp --install`：为已探测到的 agent（自动备份原文件）合并写入 MCP 配置；支持 `--target claude,cursor,gemini,windsurf,codex,pi,all`

## 使用

```bash
uh add https://github.com/owner/repo         # 收集并自动分类
uh analyze repo                              # 分析并独立复核，默认选该领域的前 3 个问题
uh add owner/repo --analyze                  # 两步合一

uh add owner/a owner/b owner/c --analyze     # 收集多个项目并同时分析
uh analyze a b c --problem state-persistence # 让多个项目回答同一个问题，便于对比
uh analyze --pending -j 5                    # 分析全部待分析的项目，同时 5 个
uh synthesize --pending                      # 对有新决策的问题做综合：合并重复模式，更新解释

uh list --domain ai-agent                    # 按领域浏览，也可用 --label 按 GitHub 标签
uh domains --json                            # 领域及项目数
uh search "中断 恢复"                         # 检索方案，--json 供程序使用
uh show repo                                 # 查看项目、问题、决策或模式
uh guide --json                              # 给任意 agent 使用的自发现说明
uh install-skill                             # 分发跨 Agent Skill
uh mcp                                       # 启动只读 stdio MCP Server
```

| 其他命令 | 用途 |
|---|---|
| `domains [--json]` | 各领域的项目数 |
| `classify repo --set a,b` | 手动指定领域，之后不会被自动分类覆盖；`--auto` 恢复自动 |
| `update repo` | 更新元数据和代码。代码有变化时，已有分析标为 `stale` |
| `remove repo` | 移除项目和本地代码，保留知识记录 |
| `review repo` / `review --pending` | 复核已有的分析，例如自带的或用 `--no-review` 写入的 |
| `synthesize 问题` | 综合指定的问题 |
| `lineage repo 谱系名` | 标明两个项目同源，统计共识时只算一个样本 |
| `usage` | 按项目汇总调用次数、token 和折算费用 |
| `check [--json]` / `rebuild` | 校验全部记录 / 重新计算共识、视图和索引 |
| `doctor [--json]` | 诊断系统安装、Skill、MCP 及后端状态 |
| `init --refresh` | 升级后更新协议与方法文档，不影响你的数据 |

## 数据在哪里

全部在 `~/.underhoods`（若已存在旧目录 `~/.unders` 会自动兼容使用；可用环境变量 `UNDERHOODS_HOME` 或 `UNDERS_HOME` 修改）。都是文本文件，可以直接阅读和备份。

| 路径 | 内容 |
|---|---|
| `AGENTS.md`、`index.json` | agent 的入口：使用说明与全部条目的摘要 |
| `registry/` | 每个项目的元数据、标签、领域、commit |
| `knowledge/` | 知识记录；`views/` 是自动生成的对比矩阵、局限汇总、模式索引和领域视图 |
| `domains.yaml` | 分类规则，可以修改；改完执行 `uh classify --all` |
| `config.yaml` | 分析与复核用的 agent（支持 `claude`/`codex`/`gemini`/`opencode`/`pi`/`custom` 预设）、时限和重试 |
| `usage.jsonl` | 每次调用的用量 |
| `protocol/`、`method/`、`templates/` | 知识协议、分析方法和模板 |
| `repos/`、`staging/`、`backup/`、`locks/` | 本地代码、未通过校验的草稿、被覆盖记录的备份、写入锁 |

## 怎样分类

GitHub 标签匹配计 3 分，项目名和描述里的关键词计 1 分，两者都没有命中时才看 README 开头。一个项目最多归入 3 个领域，第一个为主领域。命令会列出依据；没有匹配时归为 `uncategorized`。

## 怎样分析

1. 按领域从问题词表里选题，也可以用 `--problem <id>` 指定。
2. agent 阅读固定 commit 的代码，在草稿区写记录。它默认只能读写文件，不能执行命令或联网。
3. 程序校验字段和引用关系，确认每条代码证据的文件和行号真实存在，引用的 issue 确实在提供的材料里。不通过时退回修改一次。
4. **独立复核**：另开一次调用，只给它逐条结论、证据和代码，不给分析过程。每条判定为通过、降级或推翻，有异议的退回修改一次，再复核改过的部分。
5. 入库并重新计算共识。修改后仍被推翻的，整个项目不入库；仅被降级的会入库，并在记录的 `x-review` 里写明原因。

复核会增加额度消耗，用 `--no-review` 可以跳过，对比矩阵里会标为「未复核」。复核者默认与分析者是同一个模型，可能有同样的盲点；在 `config.yaml` 里配置 `reviewer` 可以换一个。

### 统一综合

一批项目完成后，用 `uh synthesize` 对照一个问题的全部决策，合并重复的模式并更新解释。详见 [`protocol/SPEC.md`](protocol/SPEC.md)。

## 自带内容

首次使用时会写入 smolagents、LangGraph 和 OpenAI Agents SDK 的分析。smolagents 完整追踪了主路径，并经过独立复核；另外两个只追踪了部分路径，还没有复核，可以执行 `uh review langgraph openai-agents-python`。

## 卸载

```bash
uh install-skill --uninstall --target all   # 移除已安装的 Skill 与软链
rm -f ~/.local/bin/uh ~/.local/bin/underhoods
```

如果之前执行过 `uh mcp --install` 或 `uh setup --mcp`，从对应 agent 的 MCP 配置文件中删除 `underhoods` 项即可（`~/.claude.json`、`~/.cursor/mcp.json`、`~/.gemini/settings.json`、`~/.codeium/windsurf/mcp_config.json`、`~/.pi/agent/mcp.json`，或 `~/.codex/config.toml` 中的 `[mcp_servers.underhoods]`）。

如需同时删除全部本地数据和已克隆仓库：

```bash
rm -rf ~/.underhoods
```

## 开发

```bash
cargo test --bin uh    # 不联网，也不会调用真实的 agent
```
