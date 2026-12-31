---
type: decision
id: langgraph--control-loop-termination
protocol_version: 0.1.0
project: langgraph
problem: control-loop-termination
status: adopted
summary: 运行时不知道什么是「任务完成」：当没有节点再被触发时，图就停止；超限则抛异常。
choices:
  - facet: completion-signal
    pattern: graph-quiescence
    support: default
    evidence:
      - e1
      - e2
  - facet: completion-signal
    pattern: no-pending-action
    support: composable
    evidence:
      - e6
      - e7
    note: 由开发者用条件边实现；仓库内的现成实现已弃用
  - facet: budget
    pattern: step-budget
    support: default
    evidence:
      - e3
      - e4
    note: 默认 10007 个超步，实际近似不设限
  - facet: on-exhaustion
    pattern: raise-on-exhaustion
    support: default
    evidence:
      - e5
rationale:
  text: 把终止定义在调度层，使框架不依赖任何 agent 语义。
  evidence:
    - e10
    - e1
alternatives:
  - 由框架识别最终答案
  - 超限时让模型总结
benefits:
  - 同一套运行时可以执行 agent、批处理和固定流程
  - 终止条件是图结构，可以静态查看
costs:
  - 开发者要自己画出结束条件，画错就会循环
limitations:
  - when: 条件边写错或模型始终请求工具，且沿用默认上限
    then: 可能执行上万个超步才停下，先产生大量费用
    evidence:
      - e4
      - e9
  - when: 一个超步内并行运行许多节点
    then: 上限只数超步，不限制节点执行或模型调用的总次数
    evidence:
      - e1
      - e8
  - when: 调用方没有捕获 GraphRecursionError
    then: 用 invoke 调用时得不到返回值；若又没有配置检查点，中间结果也无法取回
    evidence:
      - e5
evidence:
  - id: e1
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/main.py#L490-L503
    supports: 计划、执行、更新三阶段循环，直到没有 actor 被选中或达到最大步数
  - id: e2
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_loop.py#L697-L700
    supports: 没有可执行任务时状态为 done
  - id: e3
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_loop.py#L688-L693
    supports: 步数超过 stop 时状态为 out_of_steps
  - id: e4
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/_internal/_config.py#L42-L44
    supports: 默认上限为 10007，可用环境变量覆盖
  - id: e5
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/main.py#L3160-L3170
    supports: out_of_steps 时抛出 GraphRecursionError
  - id: e6
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/prebuilt/langgraph/prebuilt/chat_agent_executor.py#L832-L842
    supports: 预置 agent 在没有工具调用时走向 END
  - id: e7
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/prebuilt/langgraph/prebuilt/chat_agent_executor.py#L275-L278
    supports: 该预置 agent 已弃用，迁往 langchain
  - id: e8
    level: history
    url: https://github.com/langchain-ai/langgraph/issues/5883
    accessed: '2026-12-30'
    state: closed
    supports: 维护者指出：上限按超步计算，不按单个节点计算
  - id: e9
    level: history
    url: https://github.com/langchain-ai/langgraph/issues/6731
    accessed: '2026-12-30'
    state: closed
    supports: 有报告称：agent 反复循环，直到触发递归上限（该例把上限设为 20）
  - id: e10
    level: inference
    basis: README 自称低层编排框架，且运行时只识别任务是否存在
    supports: 运行时不需要懂 agent 语义，因而能承载任意工作流
confidence: high
open_questions: []
tags:
  - agent-loop
---

## 机制

每一轮先找出订阅了「上一步更新过的通道」的节点，并行执行，再统一写入更新。没有节点被选中即为结束。所以「走到 END」的真实含义是：没有触发任何后续节点。

## 反证与核对

默认上限曾是 25（见较早的 issue），在固定的 commit 上是 10007。旧资料中「LangGraph 默认会在 25 步停下」的说法已不成立。
