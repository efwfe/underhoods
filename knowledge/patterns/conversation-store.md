---
type: pattern
id: conversation-store
protocol_version: 0.1.0
name: 会话存储
problem: state-persistence
facet: durable-unit
intent: 只持久化对话历史，供下一次运行使用。
use_when:
  - 多轮对话
  - 运行本身很短
avoid_when:
  - 需要恢复执行到一半的任务
mechanism: 运行前读取历史，运行中追加新条目。决策者是框架，后端由开发者选择。
tradeoffs:
  - 简单，后端易替换
  - 不知道执行停在哪里；中途取消可能留下不完整的历史
variants:
  - 服务端托管会话
  - 自动压缩历史
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: conversation-store`，或查看[模式索引](../views/pattern-index.md)。
