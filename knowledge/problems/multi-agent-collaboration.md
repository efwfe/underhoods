---
type: problem
id: multi-agent-collaboration
protocol_version: 0.1.0
name: 多 agent 协作
scenario: 一个任务需要不同的指令、工具或上下文，因此分给多个 agent。
forces:
  - 上下文隔离能省成本，也会丢失信息
  - 模型临场分工灵活，但难以预测
  - 共享状态方便，也带来耦合
why_hard: 把工作交出去时，要同时决定控制权和信息的归属，而两者的最优选择常常相反。
boundary: 不包括单个 agent 内的并行工具调用，也不包括跨组织的 agent 通信协议。
facets:
  - id: delegation-form
    question: 工作怎样交给另一个 agent，控制权归谁？
  - id: context-boundary
    question: 另一个 agent 能看到什么？
consensus:
  as_of: '2026-12-30'
  facets:
    - facet: delegation-form
      status: consensus
      sample:
        - langgraph
        - openai-agents-python
        - smolagents
      leading:
        - agent-as-tool
    - facet: context-boundary
      status: consensus
      sample:
        - langgraph
        - openai-agents-python
        - smolagents
      leading:
        - isolated-context
tags:
  - multi-agent
---

## 共识在哪里

样本为 3 个项目：smolagents、LangGraph、OpenAI Agents SDK。

- **agent 作为工具（2/3）**：smolagents 与 OpenAI Agents SDK 直接提供；LangGraph 只能自行拼出，因此不计。
- **隔离上下文（2/3）**：同样是这两家。它与前一项几乎总是成对出现。

反对理由：这个共识很脆弱。LangGraph 的 supervisor 是独立的包，不在本次范围；而 OpenAI Agents SDK 同时把 handoff 放在同等位置，说明 agent 作为工具并非唯一答案。

## 分歧从何而来

关键问题是**谁对最终答案负责**。由上级负责，就用 agent 作为工具；由专家直接面对用户，就用移交；由流程负责，就用子图。

## 怎样选择

- 汇总多个专家的结论：agent 作为工具。
- 把用户转给合适的专家：移交，并决定要不要过滤历史。
- 顺序固定，或需要并行与汇合：子图。
- 只是工具太多：先试着拆分工具或提示词，不一定需要多个 agent。
