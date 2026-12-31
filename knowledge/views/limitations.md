# 局限汇总

> 由 `unders rebuild` 生成，不要手改；不一致时以 `knowledge/decisions/` 为准。

设计时把它当检查清单：你的场景会不会触发左列的条件？

## 控制循环与终止

| 条件 | 后果 | 项目 | 最强证据 |
|---|---|---|---|
| 条件边写错或模型始终请求工具，且沿用默认上限 | 可能执行上万个超步才停下，先产生大量费用 | [LangGraph](../decisions/langgraph--control-loop-termination.md) | 代码 |
| 一个超步内并行运行许多节点 | 上限只数超步，不限制节点执行或模型调用的总次数 | [LangGraph](../decisions/langgraph--control-loop-termination.md) | 代码 |
| 调用方没有捕获 GraphRecursionError | 用 invoke 调用时得不到返回值；若又没有配置检查点，中间结果也无法取回 | [LangGraph](../decisions/langgraph--control-loop-termination.md) | 代码 |
| 模型只输出进度说明，没有调用工具，且服务端没有给出 end_turn=False | 运行提前结束，说明文字被当作最终答案 | [OpenAI Agents SDK](../decisions/openai-agents-python--control-loop-termination.md) | 代码 |
| 要求结构化输出，而模型返回空内容 | 不会报错，而是再运行一轮，消耗轮数预算 | [OpenAI Agents SDK](../decisions/openai-agents-python--control-loop-termination.md) | 代码 |
| 托管工具在一次模型响应内多次执行 | max_turns 只数模型调用，限制不了托管工具的次数 | [OpenAI Agents SDK](../decisions/openai-agents-python--control-loop-termination.md) | 代码 |
| 使用服务端会话，并在工具轮之后触及上限 | 有报告称该会话之后无法继续；issue 以 not planned 关闭 | [OpenAI Agents SDK](../decisions/openai-agents-python--control-loop-termination.md) | issue 报告 |
| 步数耗尽且未使用 return_full_result | 返回值与正常答案无法区分，调用方可能把勉强拼出的答案当成成功 | [smolagents](../decisions/smolagents--control-loop-termination.md) | 代码 |
| 步数耗尽后的那次模型调用也失败 | 错误文本成为最终答案，run() 正常返回 | [smolagents](../decisions/smolagents--control-loop-termination.md) | 代码 |
| final_answer_checks 总是拒绝答案 | 每次拒绝都消耗一步，最终仍会强制作答，而强制得到的答案不再经过检查 | [smolagents](../decisions/smolagents--control-loop-termination.md) | 代码 |
| 某个工具在整个运行期间都不可用 | 循环没有连续失败的上限，可能一直重试到步数耗尽 | [smolagents](../decisions/smolagents--control-loop-termination.md) | 代码 |

## 多 agent 协作

| 条件 | 后果 | 项目 | 最强证据 |
|---|---|---|---|
| 父图与子图只有部分键名一致 | 不一致的键被忽略，只有一条警告日志，容易变成静默错误；若没有任何键匹配，则抛出 EmptyInputError | [LangGraph](../decisions/langgraph--multi-agent-collaboration.md) | 代码 |
| 两个并行 agent 在同一步写同一个普通键 | 抛出 InvalidUpdateError，必须为该键声明合并函数 | [LangGraph](../decisions/langgraph--multi-agent-collaboration.md) | 代码 |
| 工具被并行调用，并返回指向父图的 Command | 有报告称只有一个工具的更新生效，其余工具的结果被丢弃 | [LangGraph](../decisions/langgraph--multi-agent-collaboration.md) | 代码 |
| 一次响应请求多个移交 | 只有第一个生效，其余返回「已忽略」；无法借此并行分派 | [OpenAI Agents SDK](../decisions/openai-agents-python--multi-agent-collaboration.md) | 代码 |
| 期望专家完成后回到总控 | 不会自动返回，必须注册反向移交，并且依赖模型主动请求 | [OpenAI Agents SDK](../decisions/openai-agents-python--multi-agent-collaboration.md) | 文档 |
| 移交发生在长对话之后，且未设置过滤器 | 新 agent 收到全部历史，上下文成本和无关信息一并带入 | [OpenAI Agents SDK](../decisions/openai-agents-python--multi-agent-collaboration.md) | 文档 |
| 应用在每条用户消息时都从总控 agent 启动 | 上次由哪个专家接手不会自动延续，需要应用自己记录 | [OpenAI Agents SDK](../decisions/openai-agents-python--multi-agent-collaboration.md) | 代码 |
| 同一步并行调用同一个受管 agent | 多个线程共用一个实例的记忆和步数，结果可能互相覆盖 | [smolagents](../decisions/smolagents--multi-agent-collaboration.md) | 代码 |
| 上级 CodeAgent 设置远程 executor_type，同时配置受管 agent | 构造时抛出异常；文档给出的替代做法是把整个系统放进沙箱运行 | [smolagents](../decisions/smolagents--multi-agent-collaboration.md) | 代码 |
| 后续委派需要接着上一次的工作 | 子 agent 的记忆默认已清空，上级通常要通过 task 或 additional_args 重新提供背景 | [smolagents](../decisions/smolagents--multi-agent-collaboration.md) | 代码 |
| 子 agent 运行时间较长，且界面需要展示进度 | 上级的流里看不到子 agent 的步骤；需要进度时，可给子 agent 注册 step_callbacks | [smolagents](../decisions/smolagents--multi-agent-collaboration.md) | 代码 |

## 状态与持久化

| 条件 | 后果 | 项目 | 最强证据 |
|---|---|---|---|
| 节点在 interrupt 之前有副作用 | 恢复后副作用再次发生，必须做成幂等或移到 interrupt 之后 | [LangGraph](../decisions/langgraph--state-persistence.md) | 代码 |
| 使用默认的 async 模式时进程崩溃 | 下一步可能已经开始而上一步尚未写完，最近的进度可能丢失；需要更强保证时应选 sync | [LangGraph](../decisions/langgraph--state-persistence.md) | 代码 |
| 没有传入 checkpointer | 无法使用 interrupt，也无法恢复 | [LangGraph](../decisions/langgraph--state-persistence.md) | 代码 |
| 子图自带持久检查点，并配合静态断点使用 | 有报告称可能读到上一次运行的结果 | [LangGraph](../decisions/langgraph--state-persistence.md) | issue 报告 |
| 进程在工具执行后、应用保存快照前崩溃 | 从旧快照恢复可能再次执行该工具；需要自动恢复时，文档指向外部持久执行引擎 | [OpenAI Agents SDK](../decisions/openai-agents-python--state-persistence.md) | 文档 |
| 运行在工具执行中途被取消 | 会话里可能没有这次调用的记录，下一轮模型不知道它发生过 | [OpenAI Agents SDK](../decisions/openai-agents-python--state-persistence.md) | 文档 |
| 滚动升级时新旧版本并存 | 旧版进程读不了新版快照，回滚后待审批的任务无法恢复 | [OpenAI Agents SDK](../decisions/openai-agents-python--state-persistence.md) | 文档 |
| 快照经过客户端或其他不可信渠道 | 反序列化不做认证，被篡改的状态会影响执行 | [OpenAI Agents SDK](../decisions/openai-agents-python--state-persistence.md) | 文档 |
| 进程在多步任务中途退出 | 记忆丢失；重新运行会从头开始，有副作用的工具可能重复执行 | [smolagents](../decisions/smolagents--state-persistence.md) | 代码 |
| 用 reset=False 恢复被打断的任务 | 会追加一个新的任务步骤，由模型根据历史自行判断进度，而不是从断点继续 | [smolagents](../decisions/smolagents--state-persistence.md) | 代码 |
| 用 to_dict 保存 agent 并期待恢复对话 | 只能还原配置，历史不在其中 | [smolagents](../decisions/smolagents--state-persistence.md) | 代码 |
| 自行保存步骤，再手动给 agent.memory.steps 赋值来延续历史 | 步骤的序列化与重建要自己写；agent.state 和执行器变量不在步骤列表里，需要另外保存 | [smolagents](../decisions/smolagents--state-persistence.md) | 代码 |
