---
type: pattern
id: replay-from-unit-start
protocol_version: 0.1.0
name: 从单元开头重放
problem: state-persistence
facet: resume-point
intent: 恢复时把未完成的工作单元从头再执行一遍。
use_when:
  - 工作单元是普通函数，无法保存内部位置
  - 单元可以做到幂等
avoid_when:
  - 单元内有不可重复的副作用
mechanism: 已完成单元的结果直接复用；未完成的重新调用，并填回已有的外部输入。决策者是框架。
tradeoffs:
  - 不需要特殊的语言或运行时支持
  - 副作用可能重复，需要开发者配合
variants:
  - 把中断请求的回答按顺序填回
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: replay-from-unit-start`，或查看[模式索引](../views/pattern-index.md)。
