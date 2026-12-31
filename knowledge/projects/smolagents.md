---
type: project
id: smolagents
protocol_version: 0.1.0
name: smolagents
repo: https://github.com/huggingface/smolagents
commit: e31bf18292d54d7708759a6b026f88f7cf06b6cc
analyzed_on: '2026-12-30'
lineage: smolagents
depth: full
scope:
  included:
    - agents.py 主循环与两种 agent
    - memory.py
    - local_python_executor.py 中的 final_answer 处理
    - 英文概念文档
  excluded:
    - 模型适配层 models.py
    - 远程执行器内部实现
    - Gradio 界面
    - Hub 分享
    - 沙箱安全性评估
metaphor: agent 是一个不断追加日志的 while 循环，而动作是一段 Python 程序。
concepts:
  - name: Step
    meaning: 有类型的日志条目，同时是记忆、上下文和调试信息
  - name: Tool
    meaning: 带输入说明的函数；子 agent 也以此形态出现
  - name: CodeAgent
    meaning: 把动作写成代码的 agent，一步内可组合多次工具调用
  - name: PythonExecutor
    meaning: 执行模型所写代码的环境，变量跨步骤保留
  - name: final_answer
    meaning: 模型主动结束运行的唯一方式；步数耗尽时框架会另行强制收尾并正常返回
invariants:
  - rule: 进入行动步骤后，无论 _step_stream 成功或抛错，该步骤都会写入记忆并消耗一步；例外是 step_callbacks 自身抛异常，此时步骤不会写入
    evidence:
      - e3
      - e9
      - e10
  - rule: 非流式运行正常返回时，最后一项一定是 FinalAnswerStep
    evidence:
      - e4
  - rule: 行动步骤中，模型造成的错误会反馈给模型，生成错误会终止运行；例外是超限后的收尾生成，其错误被转成答案文本返回
    evidence:
      - e5
      - e11
control:
  framework: 步数上限、错误如何回写、何时强制收尾
  developer: 工具、可导入的库、执行环境、答案检查
  model: 用什么工具、怎样组合、何时结束
non_goals:
  - 不提供内置持久化
  - 不提供工作流图或调度器
  - 建议能用确定性流程时就不要用 agent
breakdowns:
  - 「记忆只是列表」让人以为可以随意续跑，但没有跨进程恢复
  - 「agent 就是函数」在并行时失效，因为实例带有可变状态
  - 一步可以包含许多次工具调用，因此步数不等于动作数
evidence:
  - id: e1
    level: doc
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/docs/source/en/conceptual_guides/intro_agents.md#L25-L33
    supports: 多步 agent 的概念结构：记忆、循环、动作、观察
  - id: e2
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L542-L613
    supports: _run_stream 是唯一的主循环
  - id: e3
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L602-L606
    supports: finally 块先调用 _finalize_step，再把步骤写入记忆并计数，成功或出错都会执行
  - id: e4
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L500-L505
    supports: 非流式运行断言最后一项是 FinalAnswerStep
  - id: e5
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L596-L601
    supports: 生成错误直接抛出，其他 AgentError 写入步骤后继续
  - id: e6
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L1705-L1767
    supports: CodeAgent 一步：解析代码、执行、记录观察、判断是否最终答案
  - id: e7
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L760-L772
    supports: 每轮把全部步骤重新转换为消息
  - id: e8
    level: doc
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/README.md#L35-L37
    supports: 自述为精简核心，并把代码作为动作
  - id: e9
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L622-L625
    supports: _finalize_step 直接执行 step_callbacks，没有异常保护
  - id: e10
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/memory.py#L313-L316
    supports: 回调注册表逐个调用回调，不捕获异常
  - id: e11
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L848-L855
    supports: 收尾生成失败时捕获异常，并把错误文本作为消息返回
tags:
  - agent-framework
  - code-as-action
x-review:
  reviewed_on: 2026-12-30
  passed: 3
  downgraded:
  - claim: smolagents#mental-model
    reason: 主路径、两处例外和复述测试均与代码一致：核对了 agents.py:438、542、547、596-598、603、608、625、848-855、1641；max_steps=1 时 608 行条件为 2 == 1+1，会经 849 行再调用一次模型。问题在「一句话」：「其他框架让模型选择函数，smolagents 让模型编写程序」。smolagents 自带的 ToolCallingAgent(agents.py:1215-1217)就是让模型以 JSON 式工具调用选择函数，1309-1313 把工具列表交给模型，1378-1393 按名称执行。记录的 scope 也写明包含「两种 agent」，因此这句话和 metaphor「动作是一段 Python 程序」只对 CodeAgent 成立。所列证据也没有一条涉及其他框架。另有小误：步骤 8 写「否则步骤写入记忆」，而 602-606 的 finally 在得到最终答案时同样写入。
---

## 一句话

其他框架让模型**选择**函数，smolagents 让模型**编写**程序，框架只负责执行、记录、再问一次。

## 主路径

以 `CodeAgent(tools, model).run(task)` 为例，行号均指 `src/smolagents/agents.py`：

1. `run()`（438）清空记忆，追加 `TaskStep`，把变量和工具送进 Python 执行器。
2. `_run_stream()`（542）进入循环。到了规划周期就先生成一个 `PlanningStep`。
3. 建立空的 `ActionStep`，交给 `_step_stream()`（1641）。
4. 把全部历史步骤转成消息，调用模型，得到文本。
5. 从文本中解析代码块。解析失败属于模型的错误，写入步骤后继续下一轮。
6. 执行代码。打印内容和最后一个表达式的值成为「观察」。
7. 代码若调用了 `final_answer(x)`，执行器抛出专用异常，`x` 成为答案，循环结束。
8. 否则步骤写入记忆，步数加一，回到第 2 步。
9. 步数耗尽则再调用一次模型，由它根据历史写出答案。

两处例外：

- 步骤写入记忆之前会先执行 `step_callbacks`（603、625）。回调抛异常时，异常直接传给调用方，该步骤不会写入记忆。
- 行动步骤里的生成错误会终止运行（596-598）；第 9 步的生成错误则被捕获，错误文本成为答案（848-855）。

## 预期与现实

左列是只读 README 和概念文档会得出的预期。

| 预期 | 代码里的事实 | 说明了什么 |
|---|---|---|
| 模型不再调用工具时结束 | 模型要主动结束，只能执行 `final_answer`；否则由框架在步数耗尽时强制收尾 | 结束是一个动作，不是缺少动作 |
| 超过步数会报错 | 会多问一次模型，并正常返回 | 优先保证有返回值，代价是失败不明显 |
| `reset=False` 能恢复中断的任务 | 只是在同一进程内追加新任务 | 「恢复」由模型理解，不由框架保证 |
| 子 agent 是独立个体 | 是同一个可变对象，每次调用默认清空记忆，但 `state` 和 Python 变量仍保留 | 复用方便，但并行不安全 |

## 复述测试

**问题**：把 `max_steps` 设为 1，任务需要两步，模型会被调用几次？结果是什么？

**预测**：两次。第一步没有得到答案，步数变为 2，等于 `max_steps + 1`，触发强制收尾，再调用一次模型。`run()` 返回第二次的内容，不抛异常。

**验证**（读代码，未运行）：547 行的条件、608 行的判断和 849 行的调用与预测一致。未启用规划时成立；启用规划会再多一次调用。
