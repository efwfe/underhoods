---
type: pattern
id: run-snapshot
protocol_version: 0.1.0
name: 运行快照
problem: state-persistence
facet: durable-unit
intent: 在暂停点把一次运行导出为可序列化的对象。
use_when:
  - 等待人工审批或定时唤醒
  - 由应用掌管存储
avoid_when:
  - 需要抵御随机崩溃
mechanism: 运行暂停后导出完整执行状态，由应用保存并在以后载入。决策者是应用。
tradeoffs:
  - 没有常驻的存储依赖
  - 两次导出之间的进度没有保护；快照版本需要兼容
variants:
  - 附带版本号
  - 对上下文自定义序列化
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: run-snapshot`，或查看[模式索引](../views/pattern-index.md)。
