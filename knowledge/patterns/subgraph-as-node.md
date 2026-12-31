---
type: pattern
id: subgraph-as-node
protocol_version: 0.1.0
name: 子图作为节点
problem: multi-agent-collaboration
facet: delegation-form
intent: 把 agent 嵌入更大的流程图，由连线决定协作顺序。
use_when:
  - 协作顺序可以预先设计
  - 需要并行、汇合或统一恢复
avoid_when:
  - 协作关系只能由模型临场决定
mechanism: 子流程作为一个节点参与调度，与普通节点共用状态和持久化。决策者是开发者。
tradeoffs:
  - 流程可见、可测试
  - 前期设计成本高；状态结构成为耦合点
variants:
  - 由子图跳转到父图的节点
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: subgraph-as-node`，或查看[模式索引](../views/pattern-index.md)。
