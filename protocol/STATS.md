# 统计口径

所有统计只读 frontmatter，以 `decision` 为行。`knowledge/views/` 里的内容都是派生的：与 `decision` 不一致时，以 `decision` 为准并重建。

## 展开

先把每条 `decision` 展开为 `(lineage, project, problem, facet, pattern, support)`：

1. `status: unknown`：丢弃。
2. `status: absent`：该问题的每个 facet 各产生一行 `pattern: none`。
3. `status: adopted`：每个 `choices` 项一行；没写到的 facet 不产生行。

同一 `lineage` 有多个项目时合并为一个样本：任一成员采用即算采用。

## 指标

| 指标 | 算法 | 能回答 |
|---|---|---|
| 样本 `n` | 该 facet 有行的 lineage 去重数 | 结论有多少依据 |
| 采用数 | `support` 为 `default` 或 `opt-in` 的 lineage 去重数 | 哪种做法常见 |
| 默认数 | 其中 `support: default` 的 lineage 去重数 | 项目真正推荐什么 |
| 共识状态 | 按 SPEC 第 7 节 | 是否趋同 |
| 覆盖矩阵 | 项目 × 问题，格内为 `status` 与已答 facet 数 / 总 facet 数 | 还缺什么 |
| 局限分布 | 按问题列出全部 `when → then`，标证据等级 | 共同的坑在哪 |
| 推断占比 | `inference` 证据数 / 证据总数 | 哪些结论较弱 |

一个项目可以在同一 facet 采用多个模式，所以各模式采用数之和可以大于 n。

## 判断时的注意事项

- **同时看采用数和默认数。** 采用数高但默认数低，说明「大家都提供」，不说明「大家都推荐」。
- **达到 2/3 可以是 3 个里的 2 个。** 小样本的共识很容易被下一个项目推翻，必须写出 n。
- **样本不是随机的。** 分析哪些项目由人挑选，比例不能外推到整个领域。
- **不要给项目打总分。** 局限条数多，往往只是因为查得更仔细。
