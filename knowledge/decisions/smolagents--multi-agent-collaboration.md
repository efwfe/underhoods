---
type: decision
id: smolagents--multi-agent-collaboration
protocol_version: 0.1.0
project: smolagents
problem: multi-agent-collaboration
status: adopted
summary: 子 agent 伪装成一个工具，接收 task 字符串和可选的 additional_args，返回报告字符串，由上级 agent 调用。
choices:
  - facet: delegation-form
    pattern: agent-as-tool
    support: opt-in
    evidence:
      - e1
      - e2
  - facet: context-boundary
    pattern: isolated-context
    support: default
    evidence:
      - e2
      - e3
      - e10
      - e11
    note: 隔离的是记忆：上级历史不会传入，但子 agent 的 state 与执行器变量跨委派保留。上级可用 additional_args 额外传递数据；provide_run_summary 可额外返回过程摘要
rationale:
  text: （推断）尽量复用已有的工具调用机制来表达协作，只增加少量专用配置，如 managed_agents 和报告模板。
  evidence:
    - e9
    - e8
alternatives:
  - 把对话控制权移交给另一个 agent
  - 共享状态的图
benefits:
  - 上级始终掌握流程，最终答案只有一个负责者
  - 子 agent 的中间步骤不占用上级的上下文
  - CodeAgent 可以在循环或表达式里调用子 agent
costs:
  - 上级的历史不会自动传递，需要写进 task 或 additional_args，可能遗漏信息
  - 子 agent 默认不与用户对话，除非为它配置 UserInputTool 之类的工具
limitations:
  - when: 同一步并行调用同一个受管 agent
    then: 多个线程共用一个实例的记忆和步数，结果可能互相覆盖
    evidence:
      - e4
      - e3
      - e6
  - when: 上级 CodeAgent 设置远程 executor_type，同时配置受管 agent
    then: 构造时抛出异常；文档给出的替代做法是把整个系统放进沙箱运行
    evidence:
      - e5
      - e12
      - e13
  - when: 后续委派需要接着上一次的工作
    then: 子 agent 的记忆默认已清空，上级通常要通过 task 或 additional_args 重新提供背景
    evidence:
      - e3
      - e2
      - e1
      - e10
  - when: 子 agent 运行时间较长，且界面需要展示进度
    then: 上级的流里看不到子 agent 的步骤；需要进度时，可给子 agent 注册 step_callbacks
    evidence:
      - e7
      - e2
      - e14
      - e15
evidence:
  - id: e1
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L369-L387
    supports: 受管 agent 被赋予 task、additional_args 输入和字符串输出，从而能像工具一样被调用
  - id: e2
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L870-L892
    supports: 被调用时套用任务模板并执行 run()，再把结果包装成报告返回
  - id: e3
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L480-L482
    supports: run() 默认清空记忆和监控统计；state 与执行器变量不清空
  - id: e4
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L1428-L1437
    supports: 同一步的多个工具调用在线程池中并行执行
  - id: e5
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L1610-L1612
    supports: 使用远程执行器且有受管 agent 时直接抛异常
  - id: e6
    level: history
    url: https://github.com/huggingface/smolagents/issues/1781
    accessed: '2026-12-30'
    state: open
    supports: 有报告称：同一步内并行调用同一个受管 agent，会因共享实例状态而互相覆盖
  - id: e7
    level: history
    url: https://github.com/huggingface/smolagents/issues/850
    accessed: '2026-12-30'
    state: open
    supports: 有报告称：无法流式获取受管 agent 的步骤
  - id: e8
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L1466-L1505
    supports: 工具与受管 agent 合并查找、共用参数校验，只在调用参数和报错文字上分支
  - id: e9
    level: inference
    basis: 受管 agent 被赋予工具式的输入输出说明，并与工具共用调用入口；专用部分只有 managed_agents、provide_run_summary、managed_agent 提示模板和少量分支。未找到维护者对设计理由的说明
    supports: 设计上倾向复用工具机制，只为协作增加少量专用配置
  - id: e10
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L473-L477
    supports: additional_args 合并进子 agent 的 state，并附在任务文本后面
  - id: e11
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/local_python_executor.py#L1810-L1824
    supports: 本地执行器每次执行都复用同一个 state，send_variables 只合并更新，不清空旧变量
  - id: e12
    level: doc
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/docs/source/en/tutorials/secure_code_execution.md#L195-L200
    supports: 只把代码片段送进 E2B 的方案不支持多 agent，需要让全部 agent 在 E2B 内运行
  - id: e13
    level: doc
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/docs/source/en/tutorials/secure_code_execution.md#L472-L475
    supports: 文档把「整个系统放进沙箱」列为支持多 agent 的方案，不限于 E2B
  - id: e14
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L500-L505
    supports: 非流式运行在内部收集全部步骤，只取最后的答案；受管 agent 默认以这种方式运行
  - id: e15
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L622-L625
    supports: 每个步骤结束时执行该 agent 自己的 step_callbacks
confidence: high
open_questions: []
tags:
  - multi-agent
x-review:
  reviewed_on: 2026-12-30
  passed: 8
  downgraded: []
---

## 机制

协作没有专门的调度器。`__call__` 把任务套进模板后执行 `run()`，再把结果套进报告模板。上级看到的只是一次函数返回。

上级的历史不会自动传给子 agent。上级可以把背景写进 `task`，也可以用 `additional_args` 传图片、数据表等对象，后者会进入子 agent 的 `state`。

每次委派默认清空子 agent 的记忆，但不清空 `state` 和执行器变量，所以隔离并不彻底。`__call__` 会把额外参数透传给 `run()`，因此 `CodeAgent` 写的代码可以传 `reset=False` 保留记忆；`ToolCallingAgent` 这样做会被参数校验拒绝（`tools.py:1441-1443`）。

子 agent 默认只向上级汇报。为它配置框架自带的 `UserInputTool`（`default_tools.py:93-101`）后，它可以直接询问用户。

## 反证与核对

远程执行的限制只检查当前 agent 的 `managed_agents`。本地执行的上级搭配使用远程执行器的子 agent，不会触发这个异常。

#850 的说法与代码一致：`__call__` 默认以非流式方式调用 `run()`，子步骤在内部收集，只返回一个字符串。

#1781 的共享实例说法与代码一致：线程池直接调用同一个对象，而 `run()` 会重置它的记忆和步数。没有实际运行复现。
