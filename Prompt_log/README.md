# Prompt Log

记录项目从零到现在的关键 prompt、review、决策、任务派发，作为补充 `docs/` 与 `git log` 之外的过程性叙事层。

## 当前状态

- **Log HEAD**：`0002-review-byJiahao-first-round-review-feedback`（最新归档条目）
- **Code baseline**：`0002-review-byJiahao-first-round-review-feedback`（代码当前对应的 log）
- **未决事项**：当前无

更新规则：

- 新增或合并 log 条目 → 同步更新 Log HEAD 和索引表
- 某条记录形成新的代码基线 → 更新 Code baseline 到该条记录的编号
- 某条 open 条目的 checkbox 全部勾上 → 将其 frontmatter `status` 改为 `resolved`，并在此处反映

## 规范

- 命名：`NNNN-type-byProvider-slug.md`
  - `NNNN`：4 位序号（从 0001 起）
  - `type`、`byProvider`：必须在 [`registry.toml`](registry.toml) 枚举中
  - `slug`：英文小写 hyphen-case
- 文件内部：frontmatter 英文字段，正文中文为主（保留英文术语）
- 粒度原则：优先“一轮一个主条目”；同一轮内紧邻的 review / decision / task 若构成单一闭环，可合并回同一条记录
- 归档原则：已作为后续迭代基线引用的条目不再修改；若尚未 push 或仍处同轮收敛阶段，允许合并相邻条目以降低粒度
- README 例外：本文件作为动态索引，允许持续更新（新增索引行、推进状态等）

## Git 约定

- 新 log 条目 + README 索引/状态更新 → **一个 commit**，message 形如：
  ```
  log: 0002-review-byJiahao-first-round-review-feedback
  ```
- 显著代码变更（对应某条 log 的落地）可在 commit message 带 `Ref: NNNN [Pn-m]` 关联，便于 `git log | grep` 反查：
  ```
  fix(cluster): dedupe LanceTableFactory

  Ref: 0002 P0-2
  ```
- 小改动、修文档、改 typo 等不要求关联。

## Frontmatter 模板

```yaml
---
id: 0003
type: task
provider: byJiahao
date: 2026-04-17
status: open          # open | resolved | superseded
supersedes: []
related: [0002]
---
```

## 索引

| 序号 | 类型 | Provider | 主题 | 状态 | 日期 |
|---|---|---|---|---|---|
| 0001 | spec | byJiahao | MVP 集成方案 | resolved | 2026-04-16 |
| 0002 | review | byJiahao | 第一轮 Review 与整改闭环 | resolved | 2026-04-17 |
