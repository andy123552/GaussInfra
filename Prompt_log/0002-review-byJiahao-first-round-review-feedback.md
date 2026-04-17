---
id: 0002
type: review
provider: byJiahao
date: 2026-04-17
status: resolved
supersedes: []
related: [0001]
---

# 第一轮 Review 与整改闭环

## 背景

- 输入：[`0001-spec-byJiahao-mvp-integration.md`](0001-spec-byJiahao-mvp-integration.md)
- 代码位置：`/home/zjh/Projects/GaussInfra`
- 本条已吸收本轮拆分出的决策与落地内容，作为这一轮 review 的单条闭环记录。

## Review 结论

- `P0-1`：`deps/datafusion/` 存在但未参与构建；若要后续直接修改 DataFusion 源码，当前依赖链路不成立。
- `P0-2`：`LanceTableFactory` 与 `block_on_lance` 存在重复实现，应抽成共享模块。
- `P0-3`：CLI 与 distributed 侧缺少结构化日志，可观测性不足。
- `P1-1`：分布式集成测试端口硬编码，存在 flaky 风险。
- `P1-2`：client 与 scheduler/executor 的 `SessionState` 构建不一致，存在 UDF/UDAF 解析分歧风险。
- `P1-3`：`distributed_serde.rs` 缺少异常路径测试，需要补齐 magic marker 与坏 payload 分支。

## 最终决策

- 选择让 `deps/datafusion/` 成为正式源码依赖，而不是只读参考。
- 根 `Cargo.toml` 通过 `[patch.crates-io]` 将 `datafusion*` 指向本地 `git = "file:///home/zjh/Projects/GaussInfra/deps/datafusion"`。
- `deps/datafusion/` checkout 从 `52.1.0` 调整为 `52.5.0`，与当前 Lance / Ballista / geodatafusion 依赖图收敛版本保持一致。
- `crates/framework/Cargo.toml` 固定 `datafusion = "=52.5.0"` 与 `datafusion-proto = "=52.5.0"`，避免混入双版本。

## 取舍

- 优点：`deps/datafusion/` 真正进入构建链路，且与当前依赖图兼容，后续可以基于 `52.5.0` 继续改动。
- 代价：这不是纯 `path dependency` 方案；后续若要让 DataFusion 改动生效，仍需配合本地 git source 与 lock update，未提交工作树改动不会自动参与构建。

## 整改落地

- 依赖接线：完成 root patch、framework 版本对齐、`Cargo.lock` 收敛到本地 DataFusion source。
- 代码去重：新增 `crates/framework/src/distributed_runtime.rs`，统一 `df_exec_err`、`block_on_lance`、`LanceTableFactory`、`build_distributed_session_state`。
- 可观测性：引入 `tracing` 与 `tracing-subscriber`，`main.rs` 初始化 tracing，CLI / scheduler / executor 改用结构化日志。
- SessionState 一致性：client / scheduler / executor 共用同一套 distributed `SessionState` builder。
- 测试稳定性：`integration_test.rs` 的 distributed 端口改为动态保留 / 释放。
- Serde 异常路径：增加 wrong-magic fallback、truncated payload fallback、missing-uri 返回 `DataFusionError::Execution` 的测试。
- 文档：更新 `docs/en/AGENT_PLAYBOOK.md` 的 upstream 依赖说明与代码地图。

## 与原 Review 的偏离

- 原 `P1-3` 建议“截断 buf 应直接返回 `DataFusionError::Execution`”。
- 实际落地保留了“坏 payload 回落到 Ballista fallback codec”的组合语义，只对明确属于 Lance payload 但字段缺失的情况返回 `Execution`。
- 原因是如果对所有 decode 失败一律返回 `Execution`，会破坏与 Ballista fallback codec 的组合约定。

## 验证

- `cargo fmt`
- `cargo check -p gaussinfra-framework`
- `cargo check -p gaussinfra-framework --features distributed`
- `cargo test -p gaussinfra-framework`
- `cargo test -p gaussinfra-framework --features distributed`

## 结果

- `P0-1` 至 `P1-3` 已全部关闭。
- 当前无未决事项；后续若继续修改 DataFusion，应以 `deps/datafusion@52.5.0` 为基线。

## 引用

- 代码：`crates/framework/src/distributed_runtime.rs`、`crates/framework/src/cluster.rs`、`crates/framework/src/query.rs`、`crates/framework/src/distributed_serde.rs`、`crates/framework/tests/integration_test.rs`
- 文档：`docs/en/AGENT_PLAYBOOK.md`、`docs/zh-CN/SYSTEM_DESIGN.md`
- 配置：`Cargo.toml`、`crates/framework/Cargo.toml`、`Cargo.lock`
