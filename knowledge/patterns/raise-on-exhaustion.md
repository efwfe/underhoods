---
type: pattern
id: raise-on-exhaustion
protocol_version: 0.1.0
name: 超限即报错
problem: control-loop-termination
facet: on-exhaustion
intent: 把超限当作失败，明确告知调用方。
use_when:
  - 由程序消费结果，错误必须可见
  - 超限通常意味着流程有缺陷
avoid_when:
  - 终端用户更需要一个不完整的回答
mechanism: 达到上限时抛出专用异常。决策者是框架。
tradeoffs:
  - 失败不会被误当成功
  - 调用方必须处理异常，并自行取回中间结果
variants:
  - 异常附带已完成的工作
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: raise-on-exhaustion`，或查看[模式索引](../views/pattern-index.md)。
