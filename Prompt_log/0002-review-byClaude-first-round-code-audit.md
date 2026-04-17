---
id: 0002
type: review
provider: byClaude
date: 2026-04-17
status: open
supersedes: []
related: [0001]
---

# 第一轮代码检视

## 上下文

- 输入：[`0001-spec-byJiahao-mvp-integration.md`](0001-spec-byJiahao-mvp-integration.md)
- 代码位置：`/home/zjh/Projects/GaussInfra`
- 检视范围：`docs/AGENT_PLAYBOOK.en.md`、`docs/SYSTEM_DESIGN.zh-CN.md`、`crates/framework/src/*.rs`、`crates/framework/tests/integration_test.rs`、根 `Cargo.toml`、`crates/framework/Cargo.toml`、`deps/{lance,ballista}/Cargo.toml`

## 当前实现快照

代码结构（`crates/framework/src/`，约 900 行 Rust）：

| 模块 | 行数 | 职责 |
|---|---|---|
| `main.rs` | 145 | CLI 五个子命令：`ingest`/`standalone`/`scheduler`/`executor`/`distributed-query` |
| `lib.rs` | 101 | Demo schema 与 128 维向量测试数据生成 |
| `storage.rs` | 29 | Lance `open_dataset`/`write_batches` + `LanceTableProvider` 绑定 |
| `query.rs` | 131 | `sql_query`、`vector_search`、`distributed_sql_script`、`LanceTableFactory` |
| `cluster.rs` | 342 | Scheduler/Executor 启动、`LanceFilteredReadPlanSerde` 物理扩展 codec、表注册 |
| `distributed_serde.rs` | 148 | `LanceLogicalPlanSerde`，带 magic marker `gaussinfra.lance_table_provider.v1` |
| `tests/integration_test.rs` | 190 | 3 个 smoke：standalone、distributed CSV、distributed Lance |

**与 MVP 方案的一致性**：模块切分、feature gate 名（`distributed`）、CLI 子命令匹配方案；Ballista 物理/逻辑双层 codec 组装（`ComposedPhysicalExtensionCodec` 把 `LanceFilteredReadPlanSerde` 挂到 Ballista 默认 codec 前面）是方案里"不替换 Ballista codec、只做组合"的正确落地。

**与 Playbook 不变量对照**：magic marker 稳定、feature gate 保持 opt-in、`data_path` 非自动清理、standalone 构建不拉 Ballista——全部符合。

## 依赖版本实测

起初误以为 Ballista 仍停在老版本，实测并非如此：

- `deps/lance/Cargo.toml`：独立 workspace，version 5.1.0-beta.3，内部对齐 DataFusion 52.x
- `deps/ballista/Cargo.toml`：`datafusion = "52"`、`datafusion-proto = "52"`（从 crates.io 拉）
- `crates/framework/Cargo.toml`：`datafusion = "52.5.0"`（从 crates.io 拉）
- 根 `Cargo.toml`：只有 `[workspace]`，**无 `[patch.crates-io]`**

结论：三方 DataFusion 大版本对齐（52.x），**不存在版本冲突**。但 `deps/datafusion/` submodule 实际没被任何 crate 引用——MVP 方案里"计算团队后续直接改 `deps/datafusion/` 源码"这条路当前走不通。

## 主要问题

### P0-1：依赖策略与 MVP 方案不一致（决策题）

问题：`deps/datafusion/` submodule 存在但未被引用——改里面任何文件 cargo 都感知不到。

两种选择：

- **A. 真的要改 DataFusion 源码** → 根 `Cargo.toml` 加 `[patch.crates-io]`，把 crates.io 的 52.x 重定向到 `deps/datafusion/`
- **B. 只读、不改** → 删除 submodule 或在 README 标注"只读参考"

此项需单独起 `decision` 条目拍板。

### P0-2：代码重复

- `LanceTableFactory` 在 `cluster.rs:85` 和 `query.rs:48` 各定义一份（逻辑相同）
- `block_on_lance` 在 `cluster.rs:186` 和 `distributed_serde.rs:34` 各一份

影响：副本漂移时难排查。修法：抽到共用模块（新建 `distributed_runtime.rs` 或并入 `distributed_serde.rs`）。

### P0-3：可观测性缺位

- `main.rs` 里结果输出全是 `println!`
- scheduler/executor 启动无结构化日志

`docs/SYSTEM_DESIGN.zh-CN.md` 第 10 节明确把 metrics/tracing 列为 P0。修法：加 `tracing = "0.1"` + `tracing-subscriber`，`main()` 开头 `tracing_subscriber::fmt::init()`，`println!` 换 `info!`。

### P1-1：分布式测试端口硬编码

- `integration_test.rs:74-75`：`50150`/`50151`
- `integration_test.rs:130-131`：`50160`/`50161`

影响：端口被占或并发执行时 flaky。修法：先 `TcpListener::bind("127.0.0.1:0")` 拿端口号再 drop，把数值传给 scheduler/executor。

### P1-2：统一 client/scheduler 的 SessionState 构建

- `cluster.rs:build_session_state` 注册了 `ballista_scalar_functions`/`aggregate`/`window`
- `query.rs:distributed_client_state` 未注册

影响：客户端 planner 与 executor planner 函数字典不一致时，UDF/UDAF 会在一端解析失败。当前冒烟测试全用内置函数所以没踩到。修法：抽共用 builder 两边调用。

### P1-3：补 serde 异常路径用例

目前 3 个 smoke 全是 happy path。`distributed_serde.rs` 里 magic marker 校验、buf decode 失败的分支未覆盖。Playbook 不变量第 3 条明确要求 magic marker 稳定。

修法：加两个用例——(a) 错误 magic 的 buf 应 fallback 到 Ballista codec；(b) 截断 buf 应返回 `DataFusionError::Execution` 而非 panic。

## 结论与后续

- [ ] P0-1 依赖策略：需另起 `decision` 条目拍板
- [ ] P0-2 代码去重
- [ ] P0-3 引入 `tracing`
- [ ] P1-1 随机端口化分布式测试
- [ ] P1-2 统一 client/scheduler SessionState
- [ ] P1-3 补 serde 异常路径用例

P2（`SYSTEM_DESIGN` 已列）：catalog 接口、schema 演进、benchmark 套件——P0/P1 未收敛前不动。

## 引用

- 代码：`crates/framework/src/cluster.rs`、`crates/framework/src/query.rs`、`crates/framework/src/distributed_serde.rs`、`crates/framework/tests/integration_test.rs`
- 文档：`docs/AGENT_PLAYBOOK.en.md`、`docs/SYSTEM_DESIGN.zh-CN.md`
- 配置：`Cargo.toml`、`crates/framework/Cargo.toml`、`deps/ballista/Cargo.toml`、`deps/lance/Cargo.toml`
