---
type: pattern
id: no-pending-action
protocol_version: 0.1.0
name: 无待办即完成
problem: control-loop-termination
facet: completion-signal
intent: 模型没有提出新动作时，视为完成。
use_when:
  - 对话型应用
  - 模型 API 原生支持工具调用
avoid_when:
  - 模型常在行动前先输出计划或进度
mechanism: 检查回复中是否有待执行的工具调用；没有就把文本作为最终结果。决策者是模型，但信号是隐式的。
tradeoffs:
  - 无需额外约定
  - 无法区分「做完了」和「说了一句话」
variants:
  - 用服务端的继续标志修正
  - 要求输出符合结构才算完成
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: no-pending-action`，或查看[模式索引](../views/pattern-index.md)。
