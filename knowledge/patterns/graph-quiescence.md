---
type: pattern
id: graph-quiescence
protocol_version: 0.1.0
name: 图静止即完成
problem: control-loop-termination
facet: completion-signal
intent: 没有任何节点被触发时，计算自然结束。
use_when:
  - 流程由代码或图定义
  - 同一运行时要承载多种工作流
avoid_when:
  - 只需要一个简单的 agent 循环
mechanism: 调度器每步计算被触发的节点；集合为空则停止。决策者是图结构，模型只能通过条件边间接影响。
tradeoffs:
  - 运行时不依赖 agent 语义
  - 结束条件由开发者负责画对
variants:
  - 设置显式终点节点
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: graph-quiescence`，或查看[模式索引](../views/pattern-index.md)。
