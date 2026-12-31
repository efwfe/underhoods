---
type: pattern
id: full-history-transfer
protocol_version: 0.1.0
name: 传递完整历史
problem: multi-agent-collaboration
facet: context-boundary
intent: 接手的 agent 看到此前的全部对话。
use_when:
  - 对话连续性重要
  - 历史较短
avoid_when:
  - 历史很长或含敏感内容
mechanism: 移交时默认携带全部历史，可用过滤器删减。决策者是框架，规则由开发者调整。
tradeoffs:
  - 不丢失背景
  - 成本随历史增长，还会带入无关信息
variants:
  - 删除工具记录
  - 压缩为摘要
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: full-history-transfer`，或查看[模式索引](../views/pattern-index.md)。
