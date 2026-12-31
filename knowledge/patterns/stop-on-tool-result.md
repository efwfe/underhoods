---
type: pattern
id: stop-on-tool-result
protocol_version: 0.1.0
name: 指定工具即完成
problem: control-loop-termination
facet: completion-signal
intent: 某个工具执行后，直接把它的结果作为最终输出。
use_when:
  - 工具结果本身就是用户要的内容
  - 想省去一次复述的模型调用
avoid_when:
  - 结果需要解释、汇总或校验
mechanism: 由开发者指定哪些工具会结束循环；结果不再送回模型。决策者是开发者。
tradeoffs:
  - 节省一次模型调用，输出更可控
  - 失去模型检查结果的机会
variants:
  - 首个工具即停
  - 按名单停止
  - 用函数判断
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: stop-on-tool-result`，或查看[模式索引](../views/pattern-index.md)。
