---
type: decision
id: smolagents--state-persistence
protocol_version: 0.1.0
project: smolagents
problem: state-persistence
status: absent
summary: 记忆在步骤列表中，变量在 agent.state 和执行器中；框架没有内置的落盘或跨进程恢复。
choices: []
rationale:
  text: （推断）可能是为了保持核心精简而没有内置持久化；未找到维护者对此的说明。
  evidence:
    - e8
    - e9
alternatives:
  - 每步之后写检查点
  - 提供可替换的会话存储接口
benefits:
  - 没有存储依赖，状态可以直接读写和修改
  - 步骤是有类型的对象，便于调试和重放显示
costs:
  - 长任务的可靠性要由外部系统提供
limitations:
  - when: 进程在多步任务中途退出
    then: 记忆丢失；重新运行会从头开始，有副作用的工具可能重复执行
    evidence:
      - e1
      - e5
      - e6
  - when: 用 reset=False 恢复被打断的任务
    then: 会追加一个新的任务步骤，由模型根据历史自行判断进度，而不是从断点继续
    evidence:
      - e7
      - e4
      - e2
  - when: 用 to_dict 保存 agent 并期待恢复对话
    then: 只能还原配置，历史不在其中
    evidence:
      - e3
  - when: 自行保存步骤，再手动给 agent.memory.steps 赋值来延续历史
    then: 步骤的序列化与重建要自己写；agent.state 和执行器变量不在步骤列表里，需要另外保存
    evidence:
      - e10
      - e11
      - e12
evidence:
  - id: e1
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/memory.py#L228-L234
    supports: 记忆是对象上的 Python 列表；reset 直接清空
  - id: e2
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L479-L482
    supports: run() 默认 reset=True，会清空记忆
  - id: e3
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L992-L1008
    supports: to_dict 只包含工具、模型、提示词等配置，不含记忆与当前步数
  - id: e4
    level: doc
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/docs/source/en/examples/plan_customization.md#L63-L73
    supports: 文档把 reset=False 称为恢复执行
  - id: e5
    level: history
    url: https://github.com/huggingface/smolagents/issues/945
    accessed: '2026-12-30'
    state: open
    supports: 有请求称：记忆目前只在内存里，希望能存储、恢复和重放
  - id: e6
    level: history
    url: https://github.com/huggingface/smolagents/issues/3438
    accessed: '2026-12-30'
    state: open
    supports: 有报告称：进程中途退出后重启，先前的工具会从头再执行
  - id: e7
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L490-L490
    supports: 每次 run() 都追加新的 TaskStep，而不是接续未完成的步骤
  - id: e8
    level: inference
    basis: README 强调约 1000 行核心逻辑和最少的抽象，to_dict 也没有包含运行状态；两处都没有谈到持久化的取舍，也可能只是尚未实现
    supports: 缺少持久化可能与保持核心精简有关
  - id: e9
    level: doc
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/README.md#L35-L35
    supports: 项目自述追求精简的核心和最少的抽象
  - id: e10
    level: doc
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/docs/source/en/tutorials/memory.md#L111-L112
    supports: 文档演示用另一个 agent 的步骤列表直接替换 memory.steps，没有涉及保存或载入
  - id: e11
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/agents.py#L473-L494
    supports: 附加变量存入 agent.state 并送进执行器；reset 只清空记忆和监控统计
  - id: e12
    level: code
    url: https://github.com/huggingface/smolagents/blob/e31bf18292d54d7708759a6b026f88f7cf06b6cc/src/smolagents/local_python_executor.py#L1810-L1824
    supports: 本地执行器的变量存在自己的 state 字典里，跨执行保留
confidence: high
open_questions:
  - 远程执行器中的 Python 变量在会话之间如何保留，尚未查证。
tags:
  - persistence
x-review:
  reviewed_on: 2026-12-30
  passed: 4
  downgraded:
  - claim: smolagents--state-persistence#limitation-4
    reason: 后半句成立：agent.state(agents.py:331、474)和本地执行器变量(local_python_executor.py:1779、1824)都不在 memory.steps 中；仓库里也没有从字典重建步骤的接口。但「步骤的序列化……要自己写」说过头了：memory.py:242-246 的 get_full_steps() 会把全部步骤导出为字典，66-90 的 ActionStep.dict() 与 161-172 的 PlanningStep.dict() 还用 make_json_serializable 处理了消息和 action_output，memory.md:55 也介绍了这个方法。纯文本步骤的结果基本可以直接交给 json.dumps。真正的缺口是：导出有损（自定义对象会被转成字典或字符串，图片在 84 行变成不含尺寸信息的原始 bytes，且不能直接写成 JSON），并且没有反向重建。
  - claim: smolagents--state-persistence#overview
    reason: 'absent 的主结论成立：memory.py:228-234 的记忆只是列表；agents.py:992-1007 的 to_dict 只含配置；按 persist、resume、checkpoint、reset、from_dict、memory.steps 搜索 src 与英文文档，没有找到载入步骤或跨进程恢复的接口。正文行号 agents.py:331、474，local_python_executor.py:1779、1824，memory.md:111-112 均正确；#945 和 #3438 也只写作请求或报告。细节错误在结尾：「序列化与重建要自己写」与前文「步骤可以用 get_full_steps() 导出为字典」相矛盾。memory.py:66-90、161-172、242-246 已提供到字典的序列化，缺少的是落盘和反向重建。'
---

## 机制

`AgentMemory` 就是一个列表。每一轮把整个列表重新转成消息发给模型，所以「记忆」与「上下文」是同一个东西。

变量不在这个列表里：`agent.state`（`agents.py:331`、`474`）和本地执行器的变量（`local_python_executor.py:1779`、`1824`）另外保存在内存中，`reset` 也不会清空它们。

查找范围：`agents.py`、`memory.py` 的全部公开方法，以及英文文档中的 persist、resume、checkpoint、reset。没有找到载入历史步骤的接口。

两个子问题的结论：

- **持久保存的单位**：没有。步骤可以用 `get_full_steps()` 导出为字典，但没有对应的载入接口；`to_dict` 只含配置。
- **跨进程恢复的位置**：没有。`reset=False` 只能在同一进程内继续对话，并且会追加新任务。

## 反证与核对

文档用了「Resume execution」一词，但代码显示那是同进程内的续聊。这里以代码为准。

文档还演示了手动替换 `agent.memory.steps`（`memory.md:111-112`），所以历史可以由使用者自行搬运。但序列化与重建要自己写，框架没有提供持久化接口，因此整题记为 `absent`。
