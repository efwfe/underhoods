---
type: decision
id: example--example-problem     # <project>--<problem>
protocol_version: "0.1.0"
project: example
problem: example-problem
status: adopted                  # adopted | absent | unknown
summary: 一两句话说明做法
choices:                         # 没查清的 facet 不写，放进 open_questions
  - facet: example-facet
    pattern: example-pattern     # 确认没有则写 none，support 写 n/a
    support: default             # default | opt-in | composable
    evidence: [e1]
rationale:
  text: 为什么这样选
  evidence: [e2]
alternatives: [考虑过或显而易见的其他做法]
benefits: [得到了什么]
costs: [付出了什么]
limitations:
  - when: 什么条件下
    then: 出现什么后果
    evidence: [e1]
evidence:
  - id: e1
    level: code
    url: https://github.com/owner/repo/blob/0000000000000000000000000000000000000000/src/main.py#L1-L10
    supports: 这几行证明了什么
  - id: e2
    level: inference
    basis: 根据什么推断
    supports: 推断出的理由
confidence: medium               # high | medium | low
open_questions: []
tags: []
---

## 机制

## 反证与核对

## Learn

- **何时直接照搬**：适用前提是什么。
- **何时需要改造**：哪些假设变了就要调整。
- **关键源码入口**：最值得先读的 1-2 个文件/函数。
