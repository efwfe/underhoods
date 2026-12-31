---
type: pattern
id: explicit-finish-action
protocol_version: 0.1.0
name: 显式结束动作
problem: control-loop-termination
facet: completion-signal
intent: 让模型用一个专门的动作宣布完成。
use_when:
  - 答案需要是结构化对象
  - 任务步骤多，容易把中途说明误当结论
avoid_when:
  - 以闲聊为主的对话
  - 模型经常忘记遵守调用约定
mechanism: 提供一个专用的结束工具；只有模型调用它，循环才正常结束。决策者是模型。
tradeoffs:
  - 换来明确的完成信号
  - 模型忘记调用时会空转到上限
variants:
  - 以异常实现，立即中断代码执行
  - 附带答案检查，不合格就继续循环
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: explicit-finish-action`，或查看[模式索引](../views/pattern-index.md)。
