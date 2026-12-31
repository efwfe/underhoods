---
type: decision
id: openai-agents-python--control-loop-termination
protocol_version: 0.1.0
project: openai-agents-python
problem: control-loop-termination
status: adopted
summary: 模型回复里没有待执行的动作就算完成；超过 10 轮抛异常，可注册处理器改为返回兜底输出。
choices:
  - facet: completion-signal
    pattern: no-pending-action
    support: default
    evidence:
      - e2
      - e1
  - facet: completion-signal
    pattern: stop-on-tool-result
    support: opt-in
    evidence:
      - e4
  - facet: budget
    pattern: step-budget
    support: default
    evidence:
      - e5
      - e6
    note: 默认 10 轮，可设为 None
  - facet: on-exhaustion
    pattern: raise-on-exhaustion
    support: default
    evidence:
      - e7
  - facet: on-exhaustion
    pattern: exhaustion-handler
    support: opt-in
    evidence:
      - e7
      - e8
rationale:
  text: 直接采用模型 API 的原生语义，不要求模型学习额外的结束约定。
  evidence:
    - e11
alternatives:
  - 要求模型调用专门的结束工具
  - 超限时自动让模型总结
benefits:
  - 普通对话无需任何提示即可正常结束
  - 步骤结果是封闭的几种类型，流程容易推理
  - 失败默认是显式的
costs:
  - 「说了一句话」与「做完了」难以区分，需要靠 end_turn 或结构化输出补充
limitations:
  - when: 模型只输出进度说明，没有调用工具，且服务端没有给出 end_turn=False
    then: 运行提前结束，说明文字被当作最终答案
    evidence:
      - e2
  - when: 要求结构化输出，而模型返回空内容
    then: 不会报错，而是再运行一轮，消耗轮数预算
    evidence:
      - e3
  - when: 托管工具在一次模型响应内多次执行
    then: max_turns 只数模型调用，限制不了托管工具的次数
    evidence:
      - e6
      - e10
  - when: 使用服务端会话，并在工具轮之后触及上限
    then: 有报告称该会话之后无法继续；issue 以 not planned 关闭
    evidence:
      - e9
evidence:
  - id: e1
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_internal/run_steps.py#L327-L328
    supports: 每一步的结果只能是移交、最终输出、再来一轮或中断
  - id: e2
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_internal/turn_resolution.py#L1491-L1499
    supports: 没有待执行的工具或审批，且服务端未要求继续时，进入最终输出
  - id: e3
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_internal/turn_resolution.py#L1592-L1601
    supports: 要求结构化输出却没有内容时，再运行一轮
  - id: e4
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_internal/turn_resolution.py#L881-L921
    supports: tool_use_behavior 可让工具结果直接成为最终输出
  - id: e5
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run_config.py#L52-L52
    supports: DEFAULT_MAX_TURNS 为 10
  - id: e6
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run.py#L410-L412
    supports: 一轮是一次模型调用；传 None 可取消上限
  - id: e7
    level: code
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/src/agents/run.py#L1896-L1920
    supports: 超限时先问错误处理器，没有处理器就抛出 MaxTurnsExceeded
  - id: e8
    level: doc
    url: https://github.com/openai/openai-agents-python/blob/8d6b3618f1620d71b77ff612833da445468f124d/docs/running_agents.md#L893-L895
    supports: error_handlers 支持 max_turns，可返回受控的最终输出
  - id: e9
    level: history
    url: https://github.com/openai/openai-agents-python/issues/5642
    accessed: '2026-12-30'
    state: closed
    supports: 有报告称：使用 conversation_id 且在工具轮之后超限时，工具输出未送达，后续每轮都返回 400
  - id: e10
    level: history
    url: https://github.com/openai/openai-agents-python/issues/783
    accessed: '2026-12-30'
    state: closed
    supports: 有报告称：托管的网页搜索调用不受 max_turns 限制
  - id: e11
    level: inference
    basis: 文档用「模型响应 → runner 动作」的表格定义循环，与模型 API 的响应结构一一对应
    supports: 让循环贴合模型 API 的原生语义，减少额外约定
confidence: high
open_questions: []
tags:
  - agent-loop
---

## 机制

每一轮都归结为四种 `NextStep` 之一，外层循环只对类型分支。复杂度集中在「怎样把一次响应归为其中一种」。

## 反证与核对

初看会以为「没有工具调用就结束」。代码里还有三个例外：服务端 `end_turn=False`、只有工具活动而没有消息、结构化输出为空，都会再来一轮。#5642 未在固定的 commit 上复现。
