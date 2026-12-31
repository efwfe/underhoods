---
type: pattern
id: isolated-context
protocol_version: 0.1.0
name: 隔离上下文
problem: multi-agent-collaboration
facet: context-boundary
intent: 子 agent 只看到任务描述，看不到上级的历史。
use_when:
  - 子任务会产生大量中间信息
  - 希望限制信息暴露
avoid_when:
  - 子任务依赖对话中的许多细节
mechanism: 上级写出任务文字；子 agent 从空白历史开始。决策者是上级模型。
tradeoffs:
  - 上级的上下文保持精简
  - 背景必须写全，否则子 agent 会误解
variants:
  - 附带结构化参数
  - 返回过程摘要
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: isolated-context`，或查看[模式索引](../views/pattern-index.md)。
