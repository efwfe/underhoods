---
type: pattern
id: superstep-checkpoint
protocol_version: 0.1.0
name: 逐步检查点
problem: state-persistence
facet: durable-unit
intent: 每完成一批工作，就自动保存全部状态。
use_when:
  - 任务长，不能从头重来
  - 需要回看、分叉或审计历史
avoid_when:
  - 短任务，重跑很便宜
  - 状态难以序列化
mechanism: 运行时在每个调度步骤结束后保存状态和版本。决策者是框架。
tradeoffs:
  - 随机崩溃也能恢复
  - 持续的写入开销；状态结构变更需要兼容
variants:
  - 同步、异步或仅退出时写入
  - 增量快照
tags: []
---

谁采用了它：在 `knowledge/decisions/` 中反查 `pattern: superstep-checkpoint`，或查看[模式索引](../views/pattern-index.md)。
