---
type: decision
id: openai-agents-python--multi-agent-collaboration
protocol_version: 0.1.0
project: openai-agents-python
problem: multi-agent-collaboration
status: adopted
summary: 同时提供两种协作：agent 作为工具（保留控制权）与 handoff（移交控制权）。
choices:
  - facet: delegation-form
    pattern: agent-as-tool
    support: opt-in
    evidence:
      - e3
  - facet: delegation-form
    pattern: handoff
    support: opt-in
    evidence:
      - e1
      - e2
  - facet: context-boundary
    pattern: isolated-context
    support: default
    evidence:
      - e3
    note: 用于 as_tool
  - facet: context-boundary
    pattern: full-history-transfer
    support: default
    evidence:
      - e4
      - e3
    note: 用于 handoff；可过滤
rationale:
  text: 两种结构回答不同的问题：谁对最终答案负责，以及谁与用户对话。
  evidence:
    - e7
alternatives:
  - 只提供一种协作方式
  - 用图来描述协作
benefits:
  - 选择标准清楚，文档直接对比两者
  - 移交对模型来说就是一个工具，无需新的输出格式
  - 可以混用
costs:
  - 谁在何时接管由模型决定，难以静态分析
limitations:
  - when: 一次响应请求多个移交
    then: 只有第一个生效，其余返回「已忽略」；无法借此并行分派
    evidence:
      - e5
  - when: 期望专家完成后回到总控
    then: 不会自动返回，必须注册反向移交，并且依赖模型主动请求
    evidence:
      - e6
  - when: 移交发生在长对话之后，且未设置过滤器
    then: 新 agent 收到全部历史，上下文成本和无关信息一并带入
    evidence:
      - e4
  - when: 应用在每条用户消息时都从总控 agent 启动
    then: 上次由哪个专家接手不会自动延续，需要应用自己记录
    evidence:
      - e8
      - e2
evidence:
  - id: e1
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_internal/turn_resolution.py#L651-L692
    supports: 执行移交，得到新 agent；失败时默认抛出，提供 failure_error_function 才会留在原 agent 再运行一轮
  - id: e2
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run.py#L1839-L1846
    supports: 移交后当前 agent 被替换，循环继续
  - id: e3
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/agent.py#L824-L831
    supports: as_tool 与移交的两点区别：输入是生成的还是完整历史，控制权是否转移
  - id: e4
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/handoffs.md#L112-L112
    supports: 默认让新 agent 看到全部历史，可用 input_filter 修改
  - id: e5
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_internal/turn_resolution.py#L637-L652
    supports: 一次响应含多个移交时，只执行第一个，其余被忽略
  - id: e6
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/multi_agent.md#L31-L31
    supports: 移交后控制权不会自动返回
  - id: e7
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/multi_agent.md#L22-L29
    supports: 文档给出两种模式各自的适用场景
  - id: e8
    level: history
    url: https://github.com/openai/openai-agents-python/issues/2055
    accessed: '2026-12-30'
    state: closed
    supports: 有提问称：每次都从总控 agent 启动时，后续消息不知道该交给谁
confidence: high
open_questions: []
tags:
  - multi-agent
---

## 机制

移交被表示为名为 `transfer_to_…` 的工具。模型调用后，运行器替换当前 agent，同一个循环继续。`as_tool` 则启动一次嵌套运行，结束后返回结果。

## 反证与核对

「移交会带上全部历史」只是默认行为：`input_filter` 和处于测试阶段的历史嵌套都能改变它。#2055 是使用提问而非缺陷报告，这里只用来说明需要自己管理的部分。
