---
type: problem
id: example-problem
protocol_version: "0.1.0"
name: 问题名
scenario: 什么情况下会遇到
forces: [相互拉扯的约束 A, 约束 B]
why_hard: 为什么没有显而易见的答案
boundary: 什么不属于这个问题
facets:                     # 相互独立的选择，各自统计共识
  - {id: example-facet, question: 这个子问题问的是什么？}
consensus:                  # 派生快照，由 decision 重算
  as_of: "2026-01-01"
  facets:
    - {facet: example-facet, status: insufficient, sample: [], leading: []}
tags: []
---

## 共识在哪里

## 分歧从何而来

## 怎样选择

## Learn

- **评审自查清单**：设计评审时应该追问的 2-3 个问题。
- **常见误区**：新手最容易踩的坑。
