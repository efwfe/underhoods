# 跨项目对比矩阵

> 由 `unders rebuild` 生成，不要手改；不一致时以 `knowledge/decisions/` 为准。

「默认」和「可选」算采用，「可拼装」不算。结论只代表列出的项目。

## [控制循环与终止](../problems/control-loop-termination.md)

| 子问题 | [LangGraph](../decisions/langgraph--control-loop-termination.md)（未复核） | [OpenAI Agents SDK](../decisions/openai-agents-python--control-loop-termination.md)（未复核） | [smolagents](../decisions/smolagents--control-loop-termination.md) | 状态 |
|---|---|---|---|---|
| 怎样判断任务已经完成？ | [图静止即完成](../patterns/graph-quiescence.md)（默认）<br>[无待办即完成](../patterns/no-pending-action.md)（可拼装） | [无待办即完成](../patterns/no-pending-action.md)（默认）<br>[指定工具即完成](../patterns/stop-on-tool-result.md)（可选） | [显式结束动作](../patterns/explicit-finish-action.md)（默认） | 有分歧（3 个样本） |
| 用什么防止无限循环？ | [步数预算](../patterns/step-budget.md)（默认） | [步数预算](../patterns/step-budget.md)（默认） | [步数预算](../patterns/step-budget.md)（默认） | 有共识：步数预算 3/3 |
| 到达上限之后怎么办？ | [超限即报错](../patterns/raise-on-exhaustion.md)（默认） | [超限即报错](../patterns/raise-on-exhaustion.md)（默认）<br>[超限处理器](../patterns/exhaustion-handler.md)（可选） | [超限强制作答](../patterns/forced-final-answer.md)（默认） | 有共识：超限即报错 2/3 |

## [多 agent 协作](../problems/multi-agent-collaboration.md)

| 子问题 | [LangGraph](../decisions/langgraph--multi-agent-collaboration.md)（未复核） | [OpenAI Agents SDK](../decisions/openai-agents-python--multi-agent-collaboration.md)（未复核） | [smolagents](../decisions/smolagents--multi-agent-collaboration.md) | 状态 |
|---|---|---|---|---|
| 工作怎样交给另一个 agent，控制权归谁？ | [子图作为节点](../patterns/subgraph-as-node.md)（可选）<br>[控制权移交](../patterns/handoff.md)（可拼装）<br>[agent 作为工具](../patterns/agent-as-tool.md)（可拼装） | [agent 作为工具](../patterns/agent-as-tool.md)（可选）<br>[控制权移交](../patterns/handoff.md)（可选） | [agent 作为工具](../patterns/agent-as-tool.md)（可选） | 有共识：agent 作为工具 2/3 |
| 另一个 agent 能看到什么？ | [共享状态键](../patterns/shared-state-keys.md)（默认） | [隔离上下文](../patterns/isolated-context.md)（默认）<br>[传递完整历史](../patterns/full-history-transfer.md)（默认） | [隔离上下文](../patterns/isolated-context.md)（默认） | 有共识：隔离上下文 2/3 |

## [状态与持久化](../problems/state-persistence.md)

| 子问题 | [LangGraph](../decisions/langgraph--state-persistence.md)（未复核） | [OpenAI Agents SDK](../decisions/openai-agents-python--state-persistence.md)（未复核） | [smolagents](../decisions/smolagents--state-persistence.md) | 状态 |
|---|---|---|---|---|
| 持久保存的单位是什么？ | [逐步检查点](../patterns/superstep-checkpoint.md)（可选） | [会话存储](../patterns/conversation-store.md)（可选）<br>[运行快照](../patterns/run-snapshot.md)（可选） | 无 | 有分歧（3 个样本） |
| 跨进程恢复时从哪里继续？ | [从单元开头重放](../patterns/replay-from-unit-start.md)（可选） | [从已记录步骤继续](../patterns/resume-recorded-step.md)（可选） | 无 | 有分歧（3 个样本） |
