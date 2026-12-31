---
type: decision
id: langgraph--multi-agent-collaboration
protocol_version: 0.1.0
project: langgraph
problem: multi-agent-collaboration
status: adopted
summary: agent 是图里的一个节点或子图；协作就是图的连线，通过同名状态键交换信息。
choices:
  - facet: delegation-form
    pattern: subgraph-as-node
    support: opt-in
    evidence:
      - e2
  - facet: delegation-form
    pattern: handoff
    support: composable
    evidence:
      - e4
      - e5
      - e6
    note: 用 Command 跳转父图节点实现
  - facet: delegation-form
    pattern: agent-as-tool
    support: composable
    evidence:
      - e8
    note: 把编译后的图包装成工具
  - facet: context-boundary
    pattern: shared-state-keys
    support: default
    evidence:
      - e3
rationale:
  text: 协作只是控制流的一种，不必在核心里规定拓扑。
  evidence:
    - e10
alternatives:
  - 内置 supervisor 类
  - 内置 handoff 类
benefits:
  - 可以表达流水线、并行、层级、网状等任意拓扑
  - 子图沿用同一套检查点与中断机制
costs:
  - 常见结构也要自己搭
  - 状态结构成为 agent 之间的隐式接口
limitations:
  - when: 父图与子图只有部分键名一致
    then: 不一致的键被忽略，只有一条警告日志，容易变成静默错误；若没有任何键匹配，则抛出 EmptyInputError
    evidence:
      - e3
      - e1
  - when: 两个并行 agent 在同一步写同一个普通键
    then: 抛出 InvalidUpdateError，必须为该键声明合并函数
    evidence:
      - e7
  - when: 工具被并行调用，并返回指向父图的 Command
    then: 有报告称只有一个工具的更新生效，其余工具的结果被丢弃
    evidence:
      - e9
      - e4
evidence:
  - id: e1
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_loop.py#L1266-L1267
    supports: 没有任何输入键匹配且不是恢复时，抛出 EmptyInputError
  - id: e2
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/main.py#L1183-L1206
    supports: 节点可以包含子图，框架能枚举它们
  - id: e3
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_io.py#L81-L97
    supports: 输入按通道名匹配；不在输入通道里的键被忽略并记录警告
  - id: e4
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/graph/state.py#L1777-L1779
    supports: Command.PARENT 以异常形式向上传递
  - id: e5
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_retry.py#L627-L640
    supports: 父图命令逐层冒泡到目标图
  - id: e6
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/types.py#L906-L926
    supports: Command 同时表达状态更新与跳转目标，可指向父图
  - id: e7
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/channels/last_value.py#L54-L65
    supports: 默认通道每步只接受一个值，否则抛出 InvalidUpdateError
  - id: e8
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/prebuilt/langgraph/prebuilt/tool_node.py#L1023-L1028
    supports: 源码注释提到把图作为工具调用的 supervisor 架构
  - id: e9
    level: history
    url: https://github.com/langchain-ai/langgraph/issues/7129
    accessed: '2026-12-30'
    state: open
    supports: 有报告称：三个并行工具都返回指向父图的 Command 时，状态里只留下一个工具的更新
  - id: e10
    level: inference
    basis: 核心包中没有 supervisor 或 handoff 类，只提供子图、Command 与 Send
    supports: 把协作拓扑交给开发者，框架只提供控制流原语
confidence: medium
open_questions:
  - langgraph-supervisor 等独立包不在本次范围内；若纳入，agent-as-tool 与 handoff 的 support 可能需要调整。
tags:
  - multi-agent
---

## 机制

「移交」在这里是一次跨图跳转：子图抛出携带目标的命令，由外层图接住并路由。控制流借用了异常机制。

## 反证与核对

`composable` 是有意的判断。LangGraph 能实现 handoff 和 agent-as-tool，但在固定的 commit 上，核心包没有提供直接可用的接口。#7129 指出原因是遇到第一个父图命令就抛出异常；固定的 commit 上仍有这处抛出，但没有运行复现。
