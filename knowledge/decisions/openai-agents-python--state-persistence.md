---
type: decision
id: openai-agents-python--state-persistence
protocol_version: 0.1.0
project: openai-agents-python
problem: state-persistence
status: adopted
summary: 分两层：Session 保存对话历史，RunState 保存一次未完成运行的快照；何时存快照由应用决定。
choices:
  - facet: durable-unit
    pattern: conversation-store
    support: opt-in
    evidence:
      - e1
      - e2
  - facet: durable-unit
    pattern: run-snapshot
    support: opt-in
    evidence:
      - e3
      - e5
  - facet: resume-point
    pattern: resume-recorded-step
    support: opt-in
    evidence:
      - e3
      - e4
    note: 从已记录的步骤继续，已记录结果的工具不重跑
rationale:
  text: 对话记忆与执行进度是两种不同的状态，分开保存。
  evidence:
    - e12
alternatives:
  - 每步自动写检查点
  - 把持久化完全交给外部工作流引擎
benefits:
  - 只需多轮对话时，用很轻的 Session 即可
  - 审批可以跨进程、跨天等待
  - 可替换多种存储后端
costs:
  - 两层状态需要保持一致
  - 快照格式的版本兼容成为部署问题
limitations:
  - when: 进程在工具执行后、应用保存快照前崩溃
    then: 从旧快照恢复可能再次执行该工具；需要自动恢复时，文档指向外部持久执行引擎
    evidence:
      - e6
      - e10
  - when: 运行在工具执行中途被取消
    then: 会话里可能没有这次调用的记录，下一轮模型不知道它发生过
    evidence:
      - e9
      - e11
  - when: 滚动升级时新旧版本并存
    then: 旧版进程读不了新版快照，回滚后待审批的任务无法恢复
    evidence:
      - e7
  - when: 快照经过客户端或其他不可信渠道
    then: 反序列化不做认证，被篡改的状态会影响执行
    evidence:
      - e8
evidence:
  - id: e1
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/memory/session.py#L88-L110
    supports: Session 协议按 session_id 存取对话条目
  - id: e2
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/sessions/index.md#L62-L70
    supports: 运行前自动取出历史，运行中保存新条目
  - id: e3
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_state.py#L933-L938
    supports: RunState 是人工介入流程的持久暂停与恢复边界，保存回复、条目和审批状态
  - id: e4
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_state.py#L957-L962
    supports: 恢复时先核对未写入的批次，不重跑工具；快照不得并发恢复
  - id: e5
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/human_in_the_loop.md#L235-L235
    supports: 由应用调用 to_json 或 to_string 保存快照
  - id: e6
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/human_in_the_loop.md#L256-L258
    supports: 崩溃后从旧快照恢复可能重复执行工具，应使用幂等键
  - id: e7
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/human_in_the_loop.md#L280-L280
    supports: 新版写出的快照不能被旧版读取，需要协调升级
  - id: e8
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/human_in_the_loop.md#L239-L239
    supports: 反序列化不验证快照来源，只能载入可信快照
  - id: e9
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/sessions/index.md#L72-L76
    supports: 取消或超时后，会话可能缺少已执行工具的记录
  - id: e10
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/running_agents.md#L992-L1012
    supports: 跨进程的持久编排由 Dapr、Temporal、Restate、DBOS 等集成承担
  - id: e11
    level: history
    url: https://github.com/openai/openai-agents-python/issues/6091
    accessed: '2026-12-30'
    state: closed
    supports: 有报告称：取消时，已完成的同批工具调用没有写入会话
  - id: e12
    level: inference
    basis: Session 与 RunState 是两个独立类型，文档分别用于多轮对话与审批暂停
    supports: 对话记忆与执行进度的寿命和读者不同，因此分开保存
confidence: high
open_questions:
  - 四种外部持久化集成各自的恢复粒度尚未比较。
tags:
  - persistence
  - human-in-the-loop
---

## 机制

`Session` 回答「我们聊过什么」，`RunState` 回答「这次运行停在哪」。两者可以一起使用，恢复时必须指向同一个会话存储。

## 反证与核对

`RunState` 不是自动检查点。它在暂停或应用主动导出时产生，所以不能单靠它抵御随机崩溃；文档把这种需求指向外部持久执行引擎。
