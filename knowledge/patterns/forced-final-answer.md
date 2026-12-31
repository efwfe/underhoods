---
type: pattern
id: forced-final-answer
protocol_version: 0.1.0
name: 超限强制作答
problem: control-loop-termination
facet: on-exhaustion
intent: 超限后再问一次模型，让它根据已有信息作答。
use_when:
  - 有部分答案也比没有好
  - 结果由人阅读和判断
avoid_when:
  - 下游程序会直接使用结果
  - 无法标明答案不完整
mechanism: 用专门的提示词，禁止继续行动，只要求总结。决策者是框架。
tradeoffs:
  - 总能返回内容
  - 失败被掩盖，还多一次模型调用
variants:
  - 在结果里附上超限状态
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: forced-final-answer`，或查看[模式索引](../views/pattern-index.md)。
