---
type: pattern
id: resume-recorded-step
protocol_version: 0.1.0
name: 从已记录步骤继续
problem: state-persistence
facet: resume-point
intent: 根据已保存的步骤记录，跳过做过的动作继续执行。
use_when:
  - 动作由框架统一调度，有唯一标识
  - 动作昂贵或不可重复
avoid_when:
  - 动作在框架之外直接发生
mechanism: 载入记录，核对已完成与待处理的动作，只处理剩余部分。决策者是框架。
tradeoffs:
  - 避免重复执行已记录的动作
  - 动作完成与写入记录之间崩溃时，仍可能重复
variants:
  - 与外部幂等键配合
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: resume-recorded-step`，或查看[模式索引](../views/pattern-index.md)。
