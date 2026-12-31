---
type: pattern
id: shared-state-keys
protocol_version: 0.1.0
name: 共享状态键
problem: multi-agent-collaboration
facet: context-boundary
intent: agent 通过约定好的状态字段交换信息。
use_when:
  - 交换的是结构化数据
  - 多个 agent 共同完善一份结果
avoid_when:
  - agent 由不同团队独立维护，且没有统一结构
mechanism: 上下级按同名字段传入和写回，合并规则由开发者声明。决策者是开发者。
tradeoffs:
  - 只传需要的字段，可以检查
  - 字段名是隐式契约；并行写入需要合并规则
variants:
  - 为节点声明私有输入结构
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: shared-state-keys`，或查看[模式索引](../views/pattern-index.md)。
