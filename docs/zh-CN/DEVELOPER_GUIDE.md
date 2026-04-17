# 开发者指南

这份文档面向直接修改 `GaussInfra` 代码的开发者，重点说明模块职责、调用链和扩展点。

## 1. 架构总览

```mermaid
flowchart LR
    CLI["framework CLI (main.rs)"] --> INGEST["Ingest 流程"]
    CLI --> STANDALONE["Standalone 查询流程"]
    CLI --> DIST["Distributed 流程 (feature=distributed)"]

    INGEST --> STORAGE["storage.rs (Lance 读写)"]
    STANDALONE --> QUERY["query.rs (DataFusion/Lance 查询)"]
    QUERY --> STORAGE

    DIST --> CLUSTER["cluster.rs (Scheduler/Executor 启动)"]
    DIST --> DQUERY["query.rs 分布式客户端"]
    DQUERY --> DSERDE["distributed_serde.rs (逻辑层 serde)"]
    CLUSTER --> DSERDE
    CLUSTER --> PSERDE["cluster.rs 组合物理层 serde"]

    STORAGE --> LANCE["Lance"]
    QUERY --> DF["DataFusion"]
    CLUSTER --> BALLISTA["Ballista"]
```

## 2. 模块职责

| 模块 | 职责 | 说明 |
|---|---|---|
| `main.rs` | CLI 分发和模式调度 | 尽量不放重业务逻辑 |
| `lib.rs` | 对外导出和 demo 数据生成 | 暴露公共模块和辅助函数 |
| `storage.rs` | Lance IO 边界 | 数据集读写和 table provider 转换 |
| `query.rs` | 查询执行门面 | 本地 SQL、向量检索、分布式 SQL 客户端 |
| `cluster.rs` | 分布式运行时启动 | scheduler/executor 启动、表注册、物理计划 serde |
| `distributed_serde.rs` | 逻辑层和 table-provider serde 桥接 | 保证 Lance provider 能跨 Ballista 传输 |
| `crates/framework/tests/integration_test.rs` | 端到端冒烟测试 | 覆盖单机和分布式场景 |

## 3. CLI 到代码路径映射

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

### 4.1 单机查询流程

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

### 4.2 分布式查询流程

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
    C->>B: 使用逻辑和物理 serde 覆盖启动服务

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

## 5. `cluster.rs` 与 `distributed_serde.rs`

- `distributed_serde.rs` 负责逻辑层和 table-provider 层的序列化与反序列化
- `cluster.rs` 负责物理扩展计划的序列化和 scheduler/executor 启动
- 可以简单理解为：
  - `distributed_serde.rs`：逻辑层
  - `cluster.rs`：物理层加进程编排

## 6. 数据目录与临时目录行为

- 用户指定的 `--data-path` 是持久目录，不会自动清理
- executor 启动时若目录不存在会自动创建
- 测试使用 `tempfile` 创建临时目录，测试结束自动清理

## 7. 常见扩展点

### 7.1 新增 CLI 子命令

1. 在 `main.rs` 的 `Mode` 枚举中新增分支
2. 在 `main()` 中补充匹配逻辑
3. 将真正的业务逻辑下沉到目标模块

### 7.2 新增分布式 serde 能力

1. 在 `distributed_serde.rs` 或 `cluster.rs` 中实现对应逻辑
2. 与 Ballista 默认 codec 组合，不要整体替换
3. 扩展分布式冒烟测试

### 7.3 扩展 demo 数据字段

1. 更新 `lib.rs::demo_schema`
2. 更新 `lib.rs::build_test_batches`
3. 重新验证 ingest 加 standalone 查询链路

## 8. 提交前检查

- `cargo fmt`
- `cargo check -p gaussinfra-framework`
- 若修改分布式路径：
  - `cargo check -p gaussinfra-framework --features distributed`
- 运行相关 `smoke_*` 测试
