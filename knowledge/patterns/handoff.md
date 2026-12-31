---
type: pattern
id: handoff
protocol_version: 0.1.0
name: 控制权移交
problem: multi-agent-collaboration
facet: delegation-form
intent: 把整段对话交给另一个 agent 继续。
use_when:
  - 按专长分流，例如客服转接
  - 专家应直接回答用户
avoid_when:
  - 需要汇总多个专家的结果
  - 需要并行分派
mechanism: 模型发出移交请求，运行时替换当前 agent，同一循环继续。决策者是当前模型。
tradeoffs:
  - 专家的提示词可以保持专注
  - 不会自动返回；路由由模型决定，难以预测
variants:
  - 移交时过滤历史
  - 注册反向移交
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: handoff`，或查看[模式索引](../views/pattern-index.md)。
