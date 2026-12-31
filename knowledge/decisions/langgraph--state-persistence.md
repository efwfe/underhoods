---
type: decision
id: langgraph--state-persistence
protocol_version: 0.1.0
project: langgraph
problem: state-persistence
status: adopted
summary: 每个超步后把全部通道的值与版本存为检查点；恢复时从未完成节点的开头重新执行。
choices:
  - facet: durable-unit
    pattern: superstep-checkpoint
    support: opt-in
    evidence:
      - e1
      - e2
      - e3
      - e4
  - facet: resume-point
    pattern: replay-from-unit-start
    support: opt-in
    evidence:
      - e7
      - e8
rationale:
  text: 状态是显式数据，节点是普通函数，因此在节点边界保存最自然。
  evidence:
    - e10
alternatives:
  - 只保存对话消息
  - 保存可序列化的运行快照，由调用方决定何时存
benefits:
  - 进程崩溃后可从最近的检查点继续
  - 可以查看历史、回到过去的状态并分叉
  - 并行分支里已成功的任务不必重跑
costs:
  - 每个超步都有序列化和写入开销
  - 状态必须可序列化
  - 开发者要按「可能重跑」来写节点
limitations:
  - when: 节点在 interrupt 之前有副作用
    then: 恢复后副作用再次发生，必须做成幂等或移到 interrupt 之后
    evidence:
      - e7
  - when: 使用默认的 async 模式时进程崩溃
    then: 下一步可能已经开始而上一步尚未写完，最近的进度可能丢失；需要更强保证时应选 sync
    evidence:
      - e5
      - e6
  - when: 没有传入 checkpointer
    then: 无法使用 interrupt，也无法恢复
    evidence:
      - e4
      - e7
  - when: 子图自带持久检查点，并配合静态断点使用
    then: 有报告称可能读到上一次运行的结果
    evidence:
      - e9
evidence:
  - id: e1
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/checkpoint/langgraph/checkpoint/base/__init__.py#L207-L230
    supports: 检查点以 thread_id 为主键保存和读取
  - id: e2
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/checkpoint/langgraph/checkpoint/base/__init__.py#L101-L132
    supports: 检查点包含通道值、通道版本和每个节点见过的版本
  - id: e3
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_loop.py#L807-L808
    supports: 每个超步结束后保存检查点
  - id: e4
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/graph/state.py#L1199-L1218
    supports: checkpointer 在 compile 时显式传入，用于暂停、恢复和重放
  - id: e5
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/types.py#L100-L106
    supports: sync、async、exit 三种持久化时机
  - id: e6
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/main.py#L2751-L2752
    supports: 默认持久化时机为 async
  - id: e7
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/types.py#L989-L998
    supports: 恢复时从节点开头重新执行全部逻辑，且必须启用检查点
  - id: e8
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_loop.py#L875-L888
    supports: 同一超步中已成功的任务恢复其输出，未完成的任务重新执行
  - id: e9
    level: history
    url: https://github.com/langchain-ai/langgraph/issues/9346
    accessed: '2026-12-30'
    state: open
    supports: 有报告称：checkpointer=True 的子图在静态断点后再次调用时，返回上一次的输出
  - id: e10
    level: inference
    basis: 状态以通道值和版本保存，节点只是普通函数，框架无法保存函数内部的执行位置
    supports: 选择在节点边界重放，而不是保存调用栈
confidence: high
open_questions:
  - DeltaChannel 的增量快照策略对恢复时间的影响尚未分析。
tags:
  - persistence
  - human-in-the-loop
---

## 机制

检查点除了值，还保存「每个节点见过哪些版本」。恢复时用它算出下一步该运行谁，因此不需要保存程序计数器。

## 反证与核对

「从中断处恢复」容易被理解为从 `interrupt()` 那一行继续。源码注释明确说明会从节点开头重跑，只是把已有的回答依次填回各个 `interrupt()`。#9346 没有在固定的 commit 上核对根因。
