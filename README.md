# unders

收集 GitHub 项目，自动归入领域，再用 agent 分析它们的设计。结果存成有出处的知识记录，供你学习，也供其他 agent 查询。

## 安装与接入

默认从 GitHub Releases 的 `latest` 下载预编译二进制并安装到 `~/.local/bin/unders`；**重复执行同一条命令即可更新到最新版本**（不会覆盖你的知识库数据）。分析/复核（`analyze`/`review`/`synthesize`）支持任意 agent CLI，内置 `claude`、`codex`、`gemini`、`opencode`、`pi` 预设，也支持自定义命令。

```bash
curl -fsSL https://raw.githubusercontent.com/efwfe/underhoods/main/scripts/install.sh | sh
```

安装脚本会同时创建简写软链 `ud -> unders`，之后 `ud add`、`ud search`、`ud show` 等与 `unders` 完全等价。

其他安装方式：

```bash
./scripts/install.sh --prefix /usr/local  # 安装到自定义前缀
./scripts/install.sh --version v0.1.0     # 安装指定版本
./scripts/install.sh --from-source        # 从本地源码编译安装（需要 Rust 和 git）
# 或手动从源码安装：
cargo install --path . --root ~/.local    # 安装到 ~/.local/bin/unders
unders setup                              # 初始化 ~/.unders 并分发跨 Agent Skill
```

`unders setup` 默认只安装跨 Agent Skill（不改动任何 agent 的 MCP 配置）。常用选项：

```bash
unders setup --mcp                        # 同时为已探测到的 agent 写入只读 MCP 配置
unders setup --agent auto                 # 自动检测 PATH 中的 agent CLI 并写入 config.yaml
unders doctor --json                      # 诊断二进制、数据目录、Skill、MCP 和后端状态
```

### 让任意 Agent 获取 unders

- **CLI 自发现**：任何能执行命令的 agent 都可先运行 `unders guide --json`，再使用 `search`、`show`、`list`、`domains`、`check` 的 `--json` 输出。
- **跨 Agent Skill**：以 `~/.agents/skills/unders/SKILL.md` 为单一真实来源（SSOT），自动探测并软链（不支持时复制）到本机已安装的 Claude Code、Codex、Cursor、Gemini CLI、OpenCode、Windsurf、Pi 目录。也支持仓库内标准 [`skills/unders/SKILL.md`](skills/unders/SKILL.md)。
  - `unders install-skill`：默认写入 SSOT 并同步已探测的 agent
  - `unders install-skill --target claude,cursor` / `--target all`
  - `unders install-skill --dir /custom/skills`：安装到任意自定义 agent 目录
  - `unders install-skill --list` / `--uninstall`
- **只读 MCP Server**：`unders mcp` 提供 stdio JSON-RPC 2.0 服务，仅暴露只读查询工具（`unders_search`、`unders_show`、`unders_list`、`unders_domains`、`unders_guide`）和只读 Resources（`unders://guide`、`unders://index`、`unders://views/*`、`unders://record/{kind}/{id}`）。
  - `unders mcp --print-config`：打印标准 `mcpServers` JSON 配置片段
  - `unders mcp --install`：为已探测到的 agent（自动备份原文件）合并写入 MCP 配置；支持 `--target claude,cursor,gemini,windsurf,codex,pi,all`

## 使用

```bash
unders add https://github.com/owner/repo     # 收集并自动分类
unders analyze repo                          # 分析并独立复核，默认选该领域的前 3 个问题
unders add owner/repo --analyze              # 两步合一

unders add owner/a owner/b owner/c --analyze # 收集多个项目并同时分析
unders analyze a b c --problem state-persistence   # 让多个项目回答同一个问题，便于对比
unders analyze --pending -j 5                # 分析全部待分析的项目，同时 5 个
unders synthesize --pending                  # 对有新决策的问题做综合：合并重复模式，更新解释

unders list --domain ai-agent                # 按领域浏览，也可用 --label 按 GitHub 标签
unders domains --json                         # 领域及项目数
unders search "中断 恢复"                     # 检索方案，--json 供程序使用
unders show repo                             # 查看项目、问题、决策或模式
unders guide --json                           # 给任意 agent 使用的自发现说明
unders install-skill                          # 分发跨 Agent Skill
unders mcp                                    # 启动只读 stdio MCP Server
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

全部在 `~/.unders`，可用环境变量 `UNDERS_HOME` 修改。都是文本文件，可以直接阅读和备份。

| 路径 | 内容 |
|---|---|
| `AGENTS.md`、`index.json` | agent 的入口：使用说明与全部条目的摘要 |
| `registry/` | 每个项目的元数据、标签、领域、commit |
| `knowledge/` | 知识记录；`views/` 是自动生成的对比矩阵、局限汇总、模式索引和领域视图 |
| `domains.yaml` | 分类规则，可以修改；改完执行 `unders classify --all` |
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

### 中断与失败

每完成一步都会存盘，**重跑同一条命令就从断点继续**，`--fresh` 则从头开始。遇到限流或网络故障会自动重试；额度用完或超过时限（默认每次调用 60 分钟）时停下，保留草稿。

### 同源项目

fork 或前后代项目会让共识虚高。程序根据 GitHub 的 fork 关系、README 的说法和所属组织找出疑似同源的项目，交给 agent 判断。有明确依据时 agent 会直接标为同源，并在结果里说明；其余只提醒，由你用 `unders lineage` 设置或改回。你设置过的谱系，重新分析时不会被覆盖。

### 同时分析多个项目

默认同时分析 3 个，用 `-j` 调整（1 到 16）。并行越多，额度消耗越快，也越容易触发限流。一个项目失败不影响其他项目，失败后可以单独重跑。在多个终端里同时运行也是安全的。

多个项目遇到同一个**新**问题时，会先由一个项目定义子问题，其余等它完成再开始，否则结果无法对比。所以一个新领域的第一批项目会先串行一段。

同时进行的项目看不到彼此新建的模式，可能给同一种做法起两个名字，由下面的综合来合并。

### 统一综合

分析一次只看一个项目，不会改动已有的问题和模式。一批项目完成后，用 `unders synthesize` 对照一个问题的全部决策：

1. 合并重复的模式。只有机制和决策者都相同才合并；旧名字记入别名，决策里的引用自动改写。
2. 更新模式的适用条件、取舍和变体。
3. 重写问题的解释：共识在哪里、分歧从何而来、怎样选择。

子问题、id 和决策的结论都不会被改动。程序会拒绝不合规的合并，例如某条决策把两者列为不同的做法。每处改动同样要经过独立复核，被推翻就不入库；被改和被删的文件在 `backup/` 里有备份。

综合只读已有的记录，不读代码。至少有两条决策的问题才需要综合；有新决策后会再次列入待综合。`analyze` 加 `--synthesize` 可以在分析后自动执行。

知识分四类：`project`（心智模型）、`problem`（问题场景）、`decision`（某项目的解法、代价与证据）、`pattern`（可复用的做法）。至少 3 个独立项目且 2/3 采用同一做法，才算共识。详见 [`protocol/SPEC.md`](protocol/SPEC.md)。

## 自带内容

首次使用时会写入 smolagents、LangGraph 和 OpenAI Agents SDK 的分析。smolagents 完整追踪了主路径，并经过独立复核；另外两个只追踪了部分路径，还没有复核，可以执行 `unders review langgraph openai-agents-python`。

## 开发

```bash
cargo test    # 不联网，也不会调用真实的 agent
```
