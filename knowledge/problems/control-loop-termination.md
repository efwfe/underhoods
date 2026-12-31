---
type: problem
id: control-loop-termination
protocol_version: 0.1.0
name: 控制循环与终止
scenario: 由模型决定是否继续的循环，需要在完成时停下，在失控时也能停下。
forces:
  - 让模型有足够步数完成任务，又不能无限花费
  - 总能给出结果，又不能把失败伪装成成功
  - 规则简单，又要兼容模型不守约定的情况
why_hard: 「完成」是语义判断，而程序只能检查语法信号。任何信号都会误判一部分情况。
boundary: 不包括单次模型调用的重试，也不包括步骤之间怎样编排。
facets:
  - id: completion-signal
    question: 怎样判断任务已经完成？
  - id: budget
    question: 用什么防止无限循环？
  - id: on-exhaustion
    question: 到达上限之后怎么办？
consensus:
  as_of: '2026-12-30'
  facets:
    - facet: completion-signal
      status: contested
      sample:
        - langgraph
        - openai-agents-python
        - smolagents
      leading: []
    - facet: budget
      status: consensus
      sample:
        - langgraph
        - openai-agents-python
        - smolagents
      leading:
        - step-budget
    - facet: on-exhaustion
      status: consensus
      sample:
        - langgraph
        - openai-agents-python
        - smolagents
      leading:
        - raise-on-exhaustion
tags:
  - agent-loop
---

## 共识在哪里

样本为 3 个项目：smolagents、LangGraph、OpenAI Agents SDK。

- **步数预算（3/3）**：都有上限，而且默认开启。但默认值差别极大：10 轮、20 步、10007 个超步，计数单位也不同，所以「都有上限」不等于「都有有效保护」。
- **超限即报错（2/3）**：LangGraph 与 OpenAI Agents SDK 采用。smolagents 选择强制作答。

反对理由：如果使用者是人，报错会丢掉已经得到的部分答案。这也是 OpenAI Agents SDK 另外提供处理器的原因所在（推断）。

## 分歧从何而来

完成信号三家各不相同，根源是**谁有权宣布完成**：smolagents 要求模型明说，OpenAI Agents SDK 从模型没有提出动作来推断，LangGraph 则由图结构决定。

三种信号的误判方向也不同：显式动作容易「做完了却没停」，无待办容易「没做完就停」，图静止取决于开发者是否画对。

## 怎样选择

- 对话为主：无待办即完成。
- 任务型、需要结构化结果：显式结束动作。
- 流程可以预先画出：图静止。
- 无论哪种，都应另设按费用或时间的上限，并让调用方能分辨「完成」与「超限」。
