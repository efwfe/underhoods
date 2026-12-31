---
type: pattern
id: exhaustion-handler
protocol_version: 0.1.0
name: 超限处理器
problem: control-loop-termination
facet: on-exhaustion
intent: 让应用决定超限后返回什么。
use_when:
  - 不同场景需要不同的兜底方式
avoid_when:
  - 没有明确的兜底策略
mechanism: 注册回调；它可以返回受控输出，也可以让异常继续。决策者是开发者。
tradeoffs:
  - 灵活，且默认行为仍然安全
  - 需要额外代码；忘记注册就回到默认行为
variants:
  - 按错误类型分别注册
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: exhaustion-handler`，或查看[模式索引](../views/pattern-index.md)。
