---
type: pattern
id: agent-as-tool
protocol_version: 0.1.0
name: agent 作为工具
problem: multi-agent-collaboration
facet: delegation-form
intent: 把另一个 agent 当作一次函数调用，结果返回给调用者。
use_when:
  - 由一个 agent 对最终答案负责
  - 子任务边界清楚，可以概括成文字
avoid_when:
  - 专家需要直接与用户多轮对话
mechanism: 调用者生成任务描述，子 agent 独立运行后返回结果。决策者是上级模型。
tradeoffs:
  - 控制权清晰，上下文隔离
  - 任务描述会丢失细节；过程对上级不可见
variants:
  - 返回时附过程摘要
  - 限制子 agent 的轮数
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: agent-as-tool`，或查看[模式索引](../views/pattern-index.md)。
