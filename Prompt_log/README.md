# Prompt Log

记录项目从零到现在的关键 prompt、review、决策、任务派发，作为补充 `docs/` 与 `git log` 之外的过程性叙事层。

## 当前状态

- **Log HEAD**：`0002-review-byClaude-first-round-code-audit`（最新归档条目）
- **Code baseline**：`0001-spec-byJiahao-mvp-integration`（代码当前对应的 log）
- **未决事项**：
  - `0002` 中 6 条 P0/P1 均未 resolve
  - P0-1 依赖策略待开 `decision` 条目拍板

更新规则：

- 新增 log 条目 → 同步更新 Log HEAD 和索引表
- 某条 task 完成、代码合并 → 更新 Code baseline 到该 task 的编号
- 某条 open 条目的 checkbox 全部勾上 → 将其 frontmatter `status` 改为 `resolved`，并在此处反映

## 规范

- 命名：`NNNN-type-byProvider-slug.md`
  - `NNNN`：4 位序号（从 0001 起）
  - `type`、`byProvider`：必须在 [`registry.toml`](registry.toml) 枚举中
  - `slug`：英文小写 hyphen-case
- 文件内部：frontmatter 英文字段，正文中文为主（保留英文术语）
- 一次交互一条：每个发起点一个文件
- 归档原则：log 条目一旦写入**不再修改**；修正需新开条目并在 frontmatter `supersedes` 中引用
- README 例外：本文件作为动态索引，允许持续更新（新增索引行、推进状态等）

## Git 约定

- 新 log 条目 + README 索引/状态更新 → **一个 commit**，message 形如：
  ```
  log: 0002-review-byClaude-first-round-code-audit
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
id: 0002
type: review
provider: byClaude
date: 2026-04-17
status: open          # open | resolved | superseded
supersedes: []
related: [0001]
---
```

## 索引

| 序号 | 类型 | Provider | 主题 | 状态 | 日期 |
|---|---|---|---|---|---|
| 0001 | spec | byJiahao | MVP 集成方案 | resolved | 2026-04-16 |
| 0002 | review | byClaude | 第一轮代码检视 | open | 2026-04-17 |
