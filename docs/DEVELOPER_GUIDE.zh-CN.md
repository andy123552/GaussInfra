# DEVELOPER_GUIDE（中文）

本文档以“理解代码”为核心，重点说明架构、调用关系和扩展点。

## 1. 架构总览

```mermaid
flowchart LR
    CLI["framework CLI (main.rs)"] --> INGEST["Ingest 流程"]
    CLI --> STANDALONE["Standalone 查询流程"]
    CLI --> DIST["Distributed 流程 (feature=distributed)"]

    INGEST --> STORAGE["storage.rs（Lance 读写）"]
    STANDALONE --> QUERY["query.rs（DataFusion/Lance 查询）"]
    QUERY --> STORAGE

    DIST --> CLUSTER["cluster.rs（Scheduler/Executor 启动）"]
    DIST --> DQUERY["query.rs 分布式客户端"]
    DQUERY --> DSERDE["distributed_serde.rs（逻辑层 serde）"]
    CLUSTER --> DSERDE
    CLUSTER --> PSERDE["cluster.rs 物理层组合 serde"]

    STORAGE --> LANCE["Lance"]
    QUERY --> DF["DataFusion"]
    CLUSTER --> BALLISTA["Ballista"]
```

## 2. 模块职责

| 模块 | 职责 | 说明 |
|---|---|---|
| `main.rs` | CLI 分发与流程编排 | 尽量不放重逻辑 |
| `lib.rs` | 对外 API 和 demo 数据生成 | 也是模块导出入口 |
| `storage.rs` | Lance IO 边界 | 数据集读写 + 表提供器转换 |
| `query.rs` | 查询执行门面 | 本地 SQL、向量检索、分布式 SQL 客户端 |
| `cluster.rs` | 分布式运行时启动 | Scheduler/Executor 启动、表注册、物理计划 serde |
| `distributed_serde.rs` | 逻辑层序列化/反序列化桥接 | 让 Lance table provider 可跨 Ballista 传输 |
| `tests/integration_test.rs` | 端到端冒烟测试 | 覆盖 standalone 和 distributed |

## 3. CLI 到代码调用路径

```mermaid
flowchart TD
    M["main()"] --> I["Mode::Ingest"] --> W["storage::write_batches"]
    M --> S["Mode::Standalone"] --> O["storage::open_dataset"]
    O --> P["storage::table_provider"]
    P --> C["query::create_session"]
    C --> Q1["query::sql_query"]
    C --> Q2["query::vector_search"]

    M --> SCH["Mode::Scheduler"] --> SS["cluster::start_scheduler"]
    M --> EXE["Mode::Executor"] --> SE["cluster::start_executor"]
    M --> DQ["Mode::DistributedQuery"] --> DS["query::distributed_sql_query/script"]
```

## 4. 关键时序

### 4.1 Standalone 查询时序

```mermaid
sequenceDiagram
    participant U as 用户
    participant CLI as main.rs
    participant S as storage.rs
    participant Q as query.rs
    participant L as Lance
    participant D as DataFusion

    U->>CLI: standalone --data-path --sql
    CLI->>S: open_dataset(path)
    S->>L: Dataset::open
    CLI->>S: table_provider(dataset)
    CLI->>Q: create_session([("data", provider)])
    CLI->>Q: sql_query(ctx, sql)
    Q->>D: ctx.sql(...).collect()
    CLI->>Q: vector_search(dataset, "embedding", query, k, filter)
    Q->>L: dataset.scan().nearest(...).try_into_stream()
```

### 4.2 Distributed 查询时序

```mermaid
sequenceDiagram
    participant U as 用户
    participant CLI as main.rs
    participant C as cluster.rs
    participant B as Ballista
    participant Q as query.rs
    participant LSer as distributed_serde.rs

    U->>CLI: scheduler --bind ...
    CLI->>C: start_scheduler(...)
    C->>B: 以逻辑/物理 serde 覆盖启动 server

    U->>CLI: executor --scheduler --bind --data-path
    CLI->>C: start_executor(...)
    C->>B: start_executor_process(...)

    U->>CLI: distributed-query --scheduler --sql
    CLI->>Q: distributed_sql_script(...)
    Q->>B: SessionContext::remote_with_state(...)
    Q->>LSer: 使用 lance_ballista_logical_serde()
    B-->>Q: RecordBatches
    Q-->>CLI: 查询结果
```

## 5. `cluster.rs` 和 `distributed_serde.rs` 的关系

- `distributed_serde.rs` 负责逻辑计划/表提供器层的 serde（重点是 Lance table provider）。
- `cluster.rs` 负责物理计划扩展 serde（`FilteredReadExec`）以及调度器/执行器启动。
- 关系是“分层互补”：
  - `distributed_serde.rs`：逻辑层
  - `cluster.rs`：物理层 + 进程编排

## 6. data 与临时目录行为

- 用户传入的 `--data-path` 是持久目录，不会自动清理。
- Executor 启动时会自动创建工作目录（如果不存在）。
- 测试中的临时目录来自 `tempfile`，测试结束自动清理。

## 7. 常见扩展入口

### 7.1 新增 CLI 子命令

1. 在 `main.rs` 的 `Mode` 枚举新增分支。
2. 在 `main()` 的 `match` 中补执行分支。
3. 具体逻辑下沉到模块，避免在 `main.rs` 堆积业务代码。

### 7.2 新增分布式 serde 能力

1. 在 `distributed_serde.rs`（逻辑）或 `cluster.rs`（物理）实现对应 serde。
2. 与 Ballista 默认 codec 组合，不要全量替换默认行为。
3. 在 `integration_test.rs` 增加/扩展分布式冒烟验证。

### 7.3 扩展 demo 数据字段

1. 更新 `lib.rs::demo_schema`。
2. 更新 `lib.rs::build_test_batches`。
3. 重新验证 ingest + standalone 查询链路。

## 8. 提交前检查

- `cargo fmt`
- `cargo check -p gaussinfra-framework`
- 如果修改 distributed 代码：
  - `cargo check -p gaussinfra-framework --features distributed`
- 运行相关 `smoke_*` 冒烟测试。
