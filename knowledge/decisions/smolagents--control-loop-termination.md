---
type: decision
id: smolagents--control-loop-termination
protocol_version: 0.1.0
project: smolagents
problem: control-loop-termination
status: adopted
summary: 模型必须显式调用 final_answer 才算完成；步数耗尽时再调用一次模型，强制给出答案。
choices:
  - facet: completion-signal
    pattern: explicit-finish-action
    support: default
    evidence:
      - e1
      - e2
      - e3
  - facet: budget
    pattern: step-budget
    support: default
    evidence:
      - e4
      - e1
    note: 默认 20 步
  - facet: on-exhaustion
    pattern: forced-final-answer
    support: default
    evidence:
      - e5
      - e6
rationale:
  text: （推断）让模型自己宣布完成，并在步数耗尽时尽量给出返回值，而不是抛异常。
  evidence:
    - e11
alternatives:
  - 以「没有工具调用」作为完成信号
  - 超限时抛异常
benefits:
  - 完成是明确动作，不必从自由文本里猜测
  - 答案不限于文本：使用本地执行器的 CodeAgent 可返回任意 Python 对象；远程执行器默认只支持可安全序列化的类型
  - final_answer_checks 可以拒绝答案，让循环继续
costs:
  - 要主动完成，模型必须调用一次 final_answer，否则会耗尽步数后强制收尾
  - 超限时额外产生一次模型调用
limitations:
  - when: 步数耗尽且未使用 return_full_result
    then: 返回值与正常答案无法区分，调用方可能把勉强拼出的答案当成成功
    evidence:
      - e5
      - e7
  - when: 步数耗尽后的那次模型调用也失败
    then: 错误文本成为最终答案，run() 正常返回
    evidence:
      - e6
      - e9
  - when: final_answer_checks 总是拒绝答案
    then: 每次拒绝都消耗一步，最终仍会强制作答，而强制得到的答案不再经过检查
    evidence:
      - e8
      - e5
  - when: 某个工具在整个运行期间都不可用
    then: 循环没有连续失败的上限，可能一直重试到步数耗尽
    evidence:
      - e1
      - e10
evidence:
  - id: e1
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L547-L547
    supports: 循环条件：没有拿到最终答案且步数未超限
  - id: e2
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/local_python_executor.py#L1693-L1717
    supports: final_answer 被包装成抛异常的函数，执行器捕获后把 is_final_answer 置为真
  - id: e3
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L1409-L1409
    supports: 工具调用型 agent 以工具名是否为 final_answer 判断结束
  - id: e4
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L300-L300
    supports: max_steps 默认为 20
  - id: e5
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L608-L613
    supports: 超限后调用 _handle_max_steps_reached，仍产出 FinalAnswerStep
  - id: e6
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L848-L855
    supports: 最后一次模型调用失败时，异常文本被当作消息内容返回
  - id: e7
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L525-L528
    supports: 只有返回完整结果时，才能从 state 区分 max_steps_error 与 success
  - id: e8
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L591-L601
    supports: final_answer_checks 失败会抛 AgentError，被捕获后写入步骤并继续循环
  - id: e9
    level: history
    url: https://github.com/huggingface/smolagents/issues/3595
    accessed: '2026-12-30'
    state: open
    supports: 有报告称：超限后的模型调用失败时，run() 把错误文本当答案返回
  - id: e10
    level: history
    url: https://github.com/huggingface/smolagents/issues/3338
    accessed: '2026-12-30'
    state: open
    supports: 有报告称：工具持续失败时，agent 反复重试直到耗尽步数
  - id: e11
    level: inference
    basis: 概念文档用 while llm_should_continue 描述多步 agent；步数耗尽时代码再调用一次模型，而不是抛异常。行动步骤中的生成错误和用户中断仍会抛出
    supports: 把继续与否尽量交给模型，并在步数耗尽时偏好给出答案
confidence: high
open_questions: []
tags:
  - agent-loop
x-review:
  reviewed_on: 2026-12-30
  passed: 8
  downgraded:
  - claim: smolagents--control-loop-termination#overview
    reason: '主要机制成立：agents.py:547 的循环条件、300 的默认 20 步、1409 的工具名判断、591-601 的答案检查失败后继续、608-613 的强制收尾；local_python_executor.py:1635-1640 与 1693-1717 的 BaseException 包装；remote_executors.py:75 与 258-268 的序列化限制，均与正文一致。两处细节不准：(1) e7 称「只有返回完整结果时，才能从 state 区分 max_steps_error 与 success」。525-528 的 state 字段确实只在 RunResult 里，但它本身是由 memory.steps[-1].error 推出的，而 630-638 总会把带 AgentMaxStepsError 的步骤写入 memory；默认返回方式下也能检查 agent.memory.steps[-1].error，tests/test_agents.py:623、633 就是这样断言的。(2) 正文称收尾失败时「返回文本」，实际 854 行的 content 是 [{"type": "text", "text": ...}] 列表，639 行原样返回，agent_types.py:263-281 也不会把列表转成字符串，所以 run() 得到的是含错误文本的列表。'
---

## 机制

循环条件只有两个：没有最终答案，且步数未超限。`CodeAgent` 把 `final_answer` 包装成抛异常的函数，因此代码执行到它就立即停止，后面的语句不会运行。异常继承自 `BaseException`，模型写的 `except Exception` 拦不住它。

答案检查失败不会终止运行，而是作为错误写进记忆，让模型看到后重试。这一步同样消耗步数。

不是每次运行都有返回值：行动步骤中的生成错误（`agents.py:596-598`）和用户中断（`agents.py:548-549`）会直接抛出。

答案的类型取决于执行器。本地执行器直接传递对象；远程执行器要先序列化，默认 `allow_pickle=False`，遇到无法安全序列化的对象会抛 `SerializationError`（`remote_executors.py:75`、`258-268`）。

## 反证与核对

issue #3595 的说法已在固定的 commit 上核对：代码确实捕获所有异常并返回文本。#3338 只核对到「循环没有连续失败上限」，没有复现其统计结果。
