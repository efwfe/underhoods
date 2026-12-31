---
type: problem
id: state-persistence
protocol_version: 0.1.0
name: 状态与持久化
scenario: 运行可能因审批、崩溃或部署而中断，之后需要继续。
forces:
  - 恢复得越细，写入越频繁
  - 保存得越全，版本兼容越难
  - 框架代管省心，应用自管灵活
why_hard: 外部副作用与状态写入无法成为同一个原子操作，因此总存在「做了但没记下」的窗口。
boundary: 不包括跨任务的长期记忆，也不包括怎样裁剪上下文。
facets:
  - id: durable-unit
    question: 持久保存的单位是什么？
  - id: resume-point
    question: 跨进程恢复时从哪里继续？
consensus:
  as_of: '2026-12-30'
  facets:
    - facet: durable-unit
      status: contested
      sample:
        - langgraph
        - openai-agents-python
        - smolagents
      leading: []
    - facet: resume-point
      status: contested
      sample:
        - langgraph
        - openai-agents-python
        - smolagents
      leading: []
tags:
  - persistence
---

## 共识在哪里

样本为 3 个项目：smolagents、LangGraph、OpenAI Agents SDK。两个子问题都**没有共识**，三家各走一路。

唯一共同点来自局限而非做法：凡是支持恢复的项目，都把**避免重复副作用**的责任留给了开发者。

## 分歧从何而来

根源是对「中断」的假设不同：

- LangGraph 假设进程随时会死，所以每步自动保存。
- OpenAI Agents SDK 假设中断是有计划的审批，所以在暂停点导出，崩溃恢复则指向外部引擎。
- smolagents 假设任务在一个进程里跑完，所以不处理。

## 怎样选择

| 需求 | 做法 |
|---|---|
| 只要多轮对话 | 会话存储 |
| 等待审批，时间点可预期 | 运行快照 |
| 长任务，要能从任意崩溃恢复 | 逐步检查点，或外部持久执行引擎 |
| 任务短且可重跑 | 不做持久化 |

无论选哪种，有副作用的工具都应使用幂等键。
