---
type: project
id: langgraph
protocol_version: 0.1.0
name: LangGraph
repo: https://github.com/langchain-ai/langgraph
commit: 8f0eb9294b76c888c3b7398aedda3daa03ac055e
analyzed_on: '2026-12-30'
lineage: langgraph
depth: partial
scope:
  included:
    - pregel 主循环与写入算法
    - 检查点基类
    - StateGraph 编译、Command、interrupt
    - 预置 agent 的终止条件
  excluded:
    - Postgres 与 SQLite 检查点实现
    - SDK、CLI 与部署平台
    - 流式输出子系统
    - langchain.agents 与独立的 supervisor 包
metaphor: agent 是一张图上的分布式计算：节点订阅数据，数据更新触发节点。
concepts:
  - name: Channel
    meaning: 带合并规则的状态槽，节点之间唯一的通信方式
  - name: Node
    meaning: 读取通道、返回更新的普通函数
  - name: Superstep
    meaning: 一批节点并行执行后统一提交，是调度与持久化的单位
  - name: Checkpoint
    meaning: 某个超步后的全部状态与版本
  - name: Command
    meaning: 把状态更新与跳转合成一个返回值
invariants:
  - rule: 同一超步内的节点看不到彼此的更新
    evidence:
      - e2
  - rule: 写入按固定顺序应用，与完成先后无关
    evidence:
      - e3
  - rule: 启用检查点并沿用 sync 或 async 模式时，每个超步结束都会产生检查点
    evidence:
      - e4
control:
  framework: 哪些节点被触发、何时提交、何时保存
  developer: 图结构、状态与合并规则、终止条件
  model: 仅在开发者写的条件边或 Command 中影响走向
non_goals:
  - 不规定 agent 的形态
  - 不规定多 agent 拓扑
  - 不抽象提示词
breakdowns:
  - 画出来的「边」会让人以为数据沿边流动；实际是节点订阅共享状态
  - 「从中断处恢复」实际是从节点开头重跑
  - 把它当 agent 框架学会觉得繁琐；它更像带持久化的工作流引擎
evidence:
  - id: e1
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/main.py#L482-L503
    supports: Pregel 组合 actor 与 channel，按批量同步并行模型分步执行
  - id: e2
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/main.py#L496-L500
    supports: 执行阶段的更新对其他 actor 不可见，直到下一步
  - id: e3
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_algo.py#L254-L255
    supports: 按任务路径排序后再应用写入，保证顺序确定
  - id: e4
    level: code
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/libs/langgraph/langgraph/pregel/_loop.py#L807-L808
    supports: 超步结束后保存检查点
  - id: e5
    level: doc
    url: https://github.com/langchain-ai/langgraph/blob/8f0eb9294b76c888c3b7398aedda3daa03ac055e/README.md#L24-L24
    supports: 自述为构建长时间运行、有状态 agent 的低层编排框架
tags:
  - agent-framework
  - workflow-engine
---

## 一句话

LangGraph 关心的不是「agent 怎么思考」，而是「一个可能随时中断的计算，怎样才能可靠地继续」。

## 主路径

本次只追踪了调度循环，没有完整追踪公开入口，因此 `depth` 为 `partial`。行号指 `libs/langgraph/langgraph/pregel/_loop.py`：

1. `tick()`（679）检查步数，算出本步要执行的任务；没有任务就结束。
2. 若有上次未完成的写入，先还给已成功的任务。
3. 检查断点与停机请求，然后并行执行任务。
4. `after_tick()`（742）收集全部写入，按固定顺序合并进通道。
5. 保存检查点，回到第 1 步。

## 预期与现实

左列是只读 README 会得出的预期。

| 预期 | 代码里的事实 | 说明了什么 |
|---|---|---|
| 图的边决定执行顺序 | 通道更新决定触发谁 | 底层是数据驱动，图是上层写法 |
| 有合理的默认步数保护 | 默认 10007，几乎等于没有 | 成本控制由开发者负责 |
| 恢复时接着往下走 | 从节点开头重跑 | 节点必须幂等 |
