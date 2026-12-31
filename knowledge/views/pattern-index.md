# 模式索引

> 由 `unders rebuild` 生成，不要手改；不一致时以 `knowledge/decisions/` 为准。

先选问题，再对照适用与不适用条件，最后读采用该模式的决策记录。

## 控制循环与终止：怎样判断任务已经完成？

| 模式 | 适用 | 不适用 | 采用 | 可拼装 |
|---|---|---|---|---|
| [显式结束动作](../patterns/explicit-finish-action.md) | 答案需要是结构化对象；任务步骤多，容易把中途说明误当结论 | 以闲聊为主的对话；模型经常忘记遵守调用约定 | smolagents（默认） | — |
| [图静止即完成](../patterns/graph-quiescence.md) | 流程由代码或图定义；同一运行时要承载多种工作流 | 只需要一个简单的 agent 循环 | LangGraph（默认） | — |
| [无待办即完成](../patterns/no-pending-action.md) | 对话型应用；模型 API 原生支持工具调用 | 模型常在行动前先输出计划或进度 | OpenAI Agents SDK（默认） | LangGraph |
| [指定工具即完成](../patterns/stop-on-tool-result.md) | 工具结果本身就是用户要的内容；想省去一次复述的模型调用 | 结果需要解释、汇总或校验 | OpenAI Agents SDK | — |

## 控制循环与终止：用什么防止无限循环？

| 模式 | 适用 | 不适用 | 采用 | 可拼装 |
|---|---|---|---|---|
| [步数预算](../patterns/step-budget.md) | 任何由模型决定是否继续的循环 | 作为唯一的费用控制手段 | LangGraph（默认）、OpenAI Agents SDK（默认）、smolagents（默认） | — |

## 控制循环与终止：到达上限之后怎么办？

| 模式 | 适用 | 不适用 | 采用 | 可拼装 |
|---|---|---|---|---|
| [超限处理器](../patterns/exhaustion-handler.md) | 不同场景需要不同的兜底方式 | 没有明确的兜底策略 | OpenAI Agents SDK | — |
| [超限强制作答](../patterns/forced-final-answer.md) | 有部分答案也比没有好；结果由人阅读和判断 | 下游程序会直接使用结果；无法标明答案不完整 | smolagents（默认） | — |
| [超限即报错](../patterns/raise-on-exhaustion.md) | 由程序消费结果，错误必须可见；超限通常意味着流程有缺陷 | 终端用户更需要一个不完整的回答 | LangGraph（默认）、OpenAI Agents SDK（默认） | — |

## 多 agent 协作：工作怎样交给另一个 agent，控制权归谁？

| 模式 | 适用 | 不适用 | 采用 | 可拼装 |
|---|---|---|---|---|
| [agent 作为工具](../patterns/agent-as-tool.md) | 由一个 agent 对最终答案负责；子任务边界清楚，可以概括成文字 | 专家需要直接与用户多轮对话 | OpenAI Agents SDK、smolagents | LangGraph |
| [控制权移交](../patterns/handoff.md) | 按专长分流，例如客服转接；专家应直接回答用户 | 需要汇总多个专家的结果；需要并行分派 | OpenAI Agents SDK | LangGraph |
| [子图作为节点](../patterns/subgraph-as-node.md) | 协作顺序可以预先设计；需要并行、汇合或统一恢复 | 协作关系只能由模型临场决定 | LangGraph | — |

## 多 agent 协作：另一个 agent 能看到什么？

| 模式 | 适用 | 不适用 | 采用 | 可拼装 |
|---|---|---|---|---|
| [传递完整历史](../patterns/full-history-transfer.md) | 对话连续性重要；历史较短 | 历史很长或含敏感内容 | OpenAI Agents SDK（默认） | — |
| [隔离上下文](../patterns/isolated-context.md) | 子任务会产生大量中间信息；希望限制信息暴露 | 子任务依赖对话中的许多细节 | OpenAI Agents SDK（默认）、smolagents（默认） | — |
| [共享状态键](../patterns/shared-state-keys.md) | 交换的是结构化数据；多个 agent 共同完善一份结果 | agent 由不同团队独立维护，且没有统一结构 | LangGraph（默认） | — |

## 状态与持久化：持久保存的单位是什么？

| 模式 | 适用 | 不适用 | 采用 | 可拼装 |
|---|---|---|---|---|
| [会话存储](../patterns/conversation-store.md) | 多轮对话；运行本身很短 | 需要恢复执行到一半的任务 | OpenAI Agents SDK | — |
| [运行快照](../patterns/run-snapshot.md) | 等待人工审批或定时唤醒；由应用掌管存储 | 需要抵御随机崩溃 | OpenAI Agents SDK | — |
| [逐步检查点](../patterns/superstep-checkpoint.md) | 任务长，不能从头重来；需要回看、分叉或审计历史 | 短任务，重跑很便宜；状态难以序列化 | LangGraph | — |

## 状态与持久化：跨进程恢复时从哪里继续？

| 模式 | 适用 | 不适用 | 采用 | 可拼装 |
|---|---|---|---|---|
| [从单元开头重放](../patterns/replay-from-unit-start.md) | 工作单元是普通函数，无法保存内部位置；单元可以做到幂等 | 单元内有不可重复的副作用 | LangGraph | — |
| [从已记录步骤继续](../patterns/resume-recorded-step.md) | 动作由框架统一调度，有唯一标识；动作昂贵或不可重复 | 动作在框架之外直接发生 | OpenAI Agents SDK | — |
