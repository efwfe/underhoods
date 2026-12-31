---
type: project
id: openai-agents-python
protocol_version: 0.1.0
name: OpenAI Agents SDK
repo: https://github.com/openai/openai-agents-python
commit: 8d6b3618f1620d71b77ff612833da445468f124d
analyzed_on: '2026-12-30'
lineage: openai-agents-python
depth: partial
scope:
  included:
    - 运行循环与步骤归类
    - handoff 与 as_tool
    - Session 与 RunState
    - 相关英文文档
  excluded:
    - 语音与实时 agent
    - 沙箱 agent
    - MCP
    - 追踪导出
    - 外部持久化集成的实现
metaphor: agent 是一份配置，Runner 是解释器：读模型的回复，决定下一步。
concepts:
  - name: Agent
    meaning: 指令、工具、移交目标与护栏的声明，本身不运行
  - name: Runner
    meaning: 执行循环，持有全部运行时行为
  - name: NextStep
    meaning: 每轮的结论：移交、完成、再来、中断
  - name: Handoff
    meaning: 以工具形式出现的控制权转移
  - name: Session
    meaning: 跨运行的对话历史
  - name: RunState
    meaning: 一次未完成运行的可序列化快照
invariants:
  - rule: 每一轮的结果都归为四种 NextStep 之一
    evidence:
      - e2
  - rule: 任一时刻只有一个当前 agent
    evidence:
      - e4
control:
  framework: 如何解释模型回复、轮数上限、何时保存会话
  developer: 有哪些 agent 与移交目标、审批策略、何时保存快照
  model: 是否继续、调用什么、交给谁
non_goals:
  - 不提供工作流图，代码编排直接用 Python
  - 不内置崩溃恢复，指向外部持久执行引擎
breakdowns:
  - 「原语很少」指公开接口；内部的轮次处理有数千行，边界情况很多
  - 「任一时刻只有一个 agent」不包括 as_tool 启动的嵌套运行
  - Agent 看似自治，其实没有任何运行时状态
evidence:
  - id: e1
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/index.md#L11-L16
    supports: 两条设计原则：原语少而够用；开箱即用且可定制
  - id: e2
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_internal/run_steps.py#L274-L328
    supports: 步骤结果的四种类型
  - id: e3
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/running_agents.md#L37-L43
    supports: 按模型响应决定下一步的对照表
  - id: e4
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run.py#L1839-L1846
    supports: 移交后替换当前 agent，同一循环继续
tags:
  - agent-framework
---

## 一句话

把模型 API 的响应语义直接变成控制流：回复里有什么，Runner 就做什么。

## 主路径

本次只追踪了非流式循环的骨架，因此 `depth` 为 `partial`：

1. `Runner.run()` 进入 `src/agents/run.py` 的 `while True`（1315）。
2. 轮数加一并检查上限（1895）。
3. 调用模型，由 `turn_resolution.py` 把回复归为一种 `NextStep`。
4. 移交则替换当前 agent（1839）；中断则返回可保存的状态；完成则过护栏后返回；否则继续。

## 预期与现实

左列是只读文档首页会得出的预期。

| 预期 | 代码里的事实 | 说明了什么 |
|---|---|---|
| 没有工具调用就结束 | 还要看 `end_turn`、有无消息、结构化输出是否为空 | 简单规则背后有许多例外 |
| 移交类似函数调用 | 控制权不会自动返回 | 更像转接电话，而不是请教同事 |
| `RunState` 等于检查点 | 只在暂停或主动导出时产生 | 面向审批，不面向随机崩溃 |
