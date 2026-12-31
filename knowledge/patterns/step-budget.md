---
type: pattern
id: step-budget
protocol_version: 0.1.0
name: 步数预算
problem: control-loop-termination
facet: budget
intent: 用循环次数上限防止无限运行。
use_when:
  - 任何由模型决定是否继续的循环
avoid_when:
  - 作为唯一的费用控制手段
mechanism: 每轮计数，超过上限就停止。决策者是框架，数值由开发者设定。
tradeoffs:
  - 实现简单，能防止失控
  - 计数单位可能与费用脱节：一步可能包含多次工具或模型调用
variants:
  - 按模型调用计数
  - 按超步计数
  - 允许取消上限
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: step-budget`，或查看[模式索引](../views/pattern-index.md)。
