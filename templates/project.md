---
type: project
id: example
protocol_version: "0.1.0"
name: 项目名
repo: https://github.com/owner/repo
commit: "0000000000000000000000000000000000000000"
analyzed_on: "2026-01-01"
lineage: example            # 同源项目填相同值
depth: partial              # full 需要追完主路径并通过复述测试
scope:
  included: [看了什么]
  excluded: [明确没看什么]
metaphor: 作者把系统看成什么，一句话
concepts:
  - {name: 概念名, meaning: 它在系统里的作用}
invariants:
  - rule: 无论如何都成立的事
    evidence: [e1]
control:                    # 谁决定什么
  framework: 框架决定的事
  developer: 开发者决定的事
  model: 模型决定的事
non_goals: [项目明确不做的事]
breakdowns: [这个隐喻在哪里会误导人]
evidence:
  - id: e1
    level: code             # code | doc | history | inference
    url: https://github.com/owner/repo/blob/0000000000000000000000000000000000000000/src/main.py#L1-L10
    supports: 这几行证明了什么
tags: []
---

## 一句话

## 主路径

从入口到返回值，逐步写出函数和行号。

## 预测与现实

| 读文档时的预测 | 代码里的事实 | 说明了什么 |
|---|---|---|

## 复述测试

如果把某个默认值改掉，会发生什么？先写答案，再验证。

## Learn

- **可借鉴设计**：最值得复用到自己项目里的 1-3 个设计点。
- **反直觉陷阱**：读代码前容易误判的地方。
- **动手验证**：一个 5 分钟内可验证的小实验或改动练习。
