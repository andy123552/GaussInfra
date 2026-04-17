---
id: 0001
type: spec
provider: byJiahao
date: 2026-04-16
status: resolved
supersedes: []
related: []
---

# MVP 集成方案：多模湖仓分布式原型（源码级集成）

> **用途**：本文档作为 AI Agent 的输入，用于在 WSL 环境上自动构建 MVP 项目。
> **技术栈**：Lance Format + DataFusion + Ballista（全 Rust 生态）
> **目标**：跑通端到端的分布式标量+向量查询
> **集成方式**：开源组件源码以 git submodule 引入，Cargo path dependency 编译，支持后续增量修改

---

## 1. 项目结构

```
gaussinfra-mvp/
├── Cargo.toml                      # workspace 根
├── deps/                           # 开源组件源码（git submodule）
│   ├── lance/                      # git submodule: lancedb/lance
│   ├── datafusion/                 # git submodule: apache/datafusion
│   └── ballista/                   # git submodule: apache/datafusion-ballista (fork)
├── crates/
│   └── framework/                  # 胶水层：组装三个开源组件
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs              # 核心组装逻辑
│           ├── main.rs             # CLI 入口
│           ├── storage.rs          # Lance 初始化与封装
│           ├── query.rs            # DataFusion 查询封装
│           └── cluster.rs          # Ballista 分布式封装
├── tests/
│   └── integration_test.rs
└── data/                           # 运行时生成
```

### 设计思路

与之前的"4 个封装 crate"不同，现在开源组件的源码直接在项目里，所以：

- **不再为每个开源组件单独建封装 crate**——直接 path dependency 引用 deps/ 下的子 crate
- **framework 是唯一的业务 crate**——负责组装、配置、启动
- **各团队后续直接改 deps/ 下的源码**——比如存储团队改 `deps/lance/`，计算团队改 `deps/datafusion/`

```
┌──────────────────────────────────────────────┐
│                 framework                     │
│  (组装层：storage.rs + query.rs + cluster.rs) │
└──────┬──────────────┬──────────────┬──────────┘
       │ path dep     │ path dep     │ path dep
       ▼              ▼              ▼
┌────────────┐ ┌────────────┐ ┌────────────┐
│ deps/lance │ │deps/data-  │ │deps/       │
│            │ │  fusion    │ │ ballista   │
│ (存储团队)  │ │ (计算团队)  │ │ (分布式团队)│
└────────────┘ └────────────┘ └────────────┘
```

---

## 2. Git Submodule 设置

```bash
# 初始化项目
mkdir gaussinfra-mvp && cd gaussinfra-mvp
git init

# 添加 submodule
git submodule add https://github.com/lancedb/lance.git deps/lance
git submodule add https://github.com/apache/datafusion.git deps/datafusion
git submodule add https://github.com/<our-org>/datafusion-ballista.git deps/ballista
# 注：ballista 用 fork 后的仓库，因为需要升级 DataFusion 版本

# 锁定到特定 commit/tag
cd deps/lance && git checkout v0.x.x && cd ../..
cd deps/datafusion && git checkout 52.1.0 && cd ../..
cd deps/ballista && git checkout main && cd ../..

git add . && git commit -m "add submodules"
```

---

## 3. 版本对齐策略

### 核心约束：所有组件必须使用同一个 DataFusion 版本

| 组件 | 当前 DataFusion 版本 | 目标 |
|------|---------------------|------|
| Lance v5.1.0-beta | 52.1.0 | 不变，作为基准 |
| DataFusion | 52.1.0 | 源码直接引用 |
| Ballista v43.0.0 | 43.x | **需升级到 52.x** |

### Ballista 升级步骤

1. Fork `apache/datafusion-ballista` 到自己的组织
2. 修改 Ballista 的 `Cargo.toml`，将所有 `datafusion-*` 依赖从 crates.io 版本改为 path dependency 指向 `deps/datafusion/`
3. 修复编译错误（主要是 DataFusion 43 → 52 的 API 变更）
4. MVP 阶段只保证核心功能（Scheduler、Executor、基本 SQL 执行）编译通过

### Workspace Cargo.toml 的 path dependency 配置

```toml
[workspace]
members = ["crates/framework"]
resolver = "2"

[workspace.dependencies]
# Lance 子 crate（path dependency 指向 submodule 内部）
lance = { path = "deps/lance/rust/lance" }
lance-core = { path = "deps/lance/rust/lance-core" }
lance-io = { path = "deps/lance/rust/lance-io" }
lance-datafusion = { path = "deps/lance/rust/lance-datafusion" }

# DataFusion 子 crate
datafusion = { path = "deps/datafusion/datafusion/core" }
datafusion-common = { path = "deps/datafusion/datafusion/common" }
datafusion-expr = { path = "deps/datafusion/datafusion/expr" }
datafusion-sql = { path = "deps/datafusion/datafusion/sql" }
datafusion-physical-plan = { path = "deps/datafusion/datafusion/physical-plan" }

# Ballista 子 crate
ballista = { path = "deps/ballista/ballista/client" }
ballista-scheduler = { path = "deps/ballista/ballista/scheduler" }
ballista-executor = { path = "deps/ballista/ballista/executor" }
ballista-core = { path = "deps/ballista/ballista/core" }

# 共享依赖
arrow = "54"
arrow-schema = "54"
arrow-array = "54"
tokio = { version = "1", features = ["full"] }
```

**关键**：Lance 内部依赖的 datafusion 也需要通过 Cargo `[patch]` 或 workspace 级别的 path override 统一指向 `deps/datafusion/`，避免出现两份 DataFusion：

```toml
[patch.crates-io]
datafusion = { path = "deps/datafusion/datafusion/core" }
datafusion-common = { path = "deps/datafusion/datafusion/common" }
datafusion-expr = { path = "deps/datafusion/datafusion/expr" }
datafusion-sql = { path = "deps/datafusion/datafusion/sql" }
datafusion-optimizer = { path = "deps/datafusion/datafusion/optimizer" }
datafusion-physical-plan = { path = "deps/datafusion/datafusion/physical-plan" }
datafusion-physical-expr = { path = "deps/datafusion/datafusion/physical-expr" }
datafusion-execution = { path = "deps/datafusion/datafusion/execution" }
datafusion-catalog = { path = "deps/datafusion/datafusion/catalog" }
# ... 根据实际编译错误补全
```

---

## 4. Framework 模块设计

### `crates/framework/Cargo.toml`

```toml
[package]
name = "gaussinfra-framework"
version = "0.1.0"
edition = "2021"

[dependencies]
# 从 workspace 继承
lance.workspace = true
lance-datafusion.workspace = true
datafusion.workspace = true
ballista.workspace = true
ballista-core.workspace = true

arrow.workspace = true
tokio.workspace = true
clap = { version = "4", features = ["derive"] }
rand = "0.8"
```

### `src/main.rs` — CLI 入口

```rust
use clap::{Parser, Subcommand};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    mode: Mode,
}

#[derive(Subcommand)]
enum Mode {
    /// 单机模式：DataFusion + Lance 直接查询
    Standalone {
        #[arg(long)]
        data_path: String,
    },
    /// 启动 Ballista Scheduler
    Scheduler {
        #[arg(long, default_value = "0.0.0.0:50050")]
        bind: String,
    },
    /// 启动 Ballista Executor
    Executor {
        #[arg(long)]
        scheduler: String,
        #[arg(long)]
        data_path: String,
    },
    /// 写入测试数据
    Ingest {
        #[arg(long)]
        data_path: String,
        #[arg(long, default_value = "10000")]
        num_rows: usize,
    },
}
```

### `src/storage.rs` — Lance 存储操作

```rust
use lance::Dataset;
use lance_datafusion::dataframe::LanceTableProvider;
use arrow::record_batch::RecordBatch;
use datafusion::datasource::TableProvider;
use std::sync::Arc;

/// 打开 Lance 数据集
pub async fn open_dataset(path: &str) -> Result<Arc<Dataset>> {
    Ok(Arc::new(Dataset::open(path).await?))
}

/// 写入数据
pub async fn write_batches(path: &str, batches: Vec<RecordBatch>) -> Result<()> {
    Dataset::write(batches, path, /* write params */).await?;
    Ok(())
}

/// 获取 DataFusion TableProvider
pub fn table_provider(dataset: Arc<Dataset>) -> Arc<dyn TableProvider> {
    Arc::new(LanceTableProvider::new(dataset, false, false))
}

/// 创建向量索引
pub async fn create_index(dataset: &Dataset, column: &str) -> Result<()> {
    dataset.create_index(
        &[column],
        IndexType::IvfPq,
        /* index params */
    ).await?;
    Ok(())
}
```

### `src/query.rs` — DataFusion 查询

```rust
use datafusion::prelude::*;
use datafusion::datasource::TableProvider;
use arrow::record_batch::RecordBatch;
use std::sync::Arc;

/// 创建 SessionContext 并注册表
pub fn create_session(tables: Vec<(&str, Arc<dyn TableProvider>)>) -> Result<SessionContext> {
    let ctx = SessionContext::new();
    for (name, provider) in tables {
        ctx.register_table(name, provider)?;
    }
    Ok(ctx)
}

/// SQL 标量查询
pub async fn sql_query(ctx: &SessionContext, sql: &str) -> Result<Vec<RecordBatch>> {
    let df = ctx.sql(sql).await?;
    Ok(df.collect().await?)
}

/// 向量 KNN 查询（通过 Lance Scanner API）
pub async fn vector_search(
    dataset: &Dataset,
    column: &str,
    query: &[f32],
    k: usize,
    filter: Option<&str>,
) -> Result<Vec<RecordBatch>> {
    let mut scanner = dataset.scan();
    scanner.nearest(column, query, k)?;
    if let Some(f) = filter {
        scanner.filter(f)?;
    }
    let batches = scanner.try_into_stream().await?.try_collect().await?;
    Ok(batches)
}
```

### `src/cluster.rs` — Ballista 分布式

```rust
use ballista::prelude::*;
use ballista_core::serde::protobuf::PhysicalExtensionCodec;
use datafusion::datasource::TableProvider;
use std::sync::Arc;

/// Lance 自定义 codec：序列化/反序列化 Lance 的物理算子
pub struct LancePhysicalCodec;

impl PhysicalExtensionCodec for LancePhysicalCodec {
    // 序列化 KNNVectorDistanceExec 等 Lance 自定义算子
    // 使得 Scheduler 可以将这些算子分发给 Executor
    fn try_decode(...) -> Result<Arc<dyn ExecutionPlan>> { ... }
    fn try_encode(...) -> Result<()> { ... }
}

/// 启动 Scheduler
pub async fn start_scheduler(bind_addr: &str) -> Result<()> {
    // 配置 Ballista Scheduler
    // 注册 LancePhysicalCodec
    // 启动 gRPC 服务
}

/// 启动 Executor
pub async fn start_executor(
    scheduler_addr: &str,
    bind_addr: &str,
    tables: Vec<(&str, Arc<dyn TableProvider>)>,
) -> Result<()> {
    // 配置 Ballista Executor
    // 注册 Lance TableProvider
    // 注册 LancePhysicalCodec
    // 连接 Scheduler
}
```

---

## 5. 端到端数据流

### 写入
```
CLI: gaussinfra-framework ingest --data-path ./data --num-rows 10000
  → storage::write_batches()
  → Lance Dataset::write()
  → ./data/ 目录下生成 Lance 文件
```

### 单机标量查询
```
CLI: gaussinfra-framework standalone --data-path ./data
> SQL: SELECT * FROM data WHERE category = 'building' LIMIT 10
  → query::create_session() 注册 LanceTableProvider
  → query::sql_query()
  → DataFusion 执行，filter pushdown 到 Lance
  → 返回结果
```

### 单机向量查询
```
> VECTOR SEARCH: column=embedding, k=10, filter=category='building'
  → query::vector_search()
  → Lance Scanner nearest() API
  → KNNVectorDistanceExec 执行
  → 返回 top-10 + _distance
```

### 分布式查询
```
终端1: gaussinfra-framework scheduler --bind 0.0.0.0:50050
终端2: gaussinfra-framework executor --scheduler 127.0.0.1:50050 --data-path ./data/shard1
终端3: gaussinfra-framework executor --scheduler 127.0.0.1:50050 --data-path ./data/shard2

客户端:
  → Ballista Client 连接 Scheduler
  → 提交 SQL
  → Scheduler 拆分 plan，分发给 Executor 1 和 2
  → 各 Executor 本地 DataFusion + Lance 执行
  → 结果汇总返回
```

---

## 6. 测试数据

```rust
// Schema
let schema = Schema::new(vec![
    Field::new("id", DataType::Int64, false),
    Field::new("name", DataType::Utf8, false),
    Field::new("category", DataType::Utf8, false),  // 'building' | 'road' | 'park' | 'water'
    Field::new("latitude", DataType::Float64, false),
    Field::new("longitude", DataType::Float64, false),
    Field::new("embedding", DataType::FixedSizeList(
        Arc::new(Field::new("item", DataType::Float32, true)), 128
    ), false),
]);

// 生成 10,000 条随机数据
// category 从 4 种随机选取
// latitude/longitude 在合理地理范围内随机
// embedding 为 128 维随机向量（后续可替换为真实 embedding）
```

---

## 7. 构建与运行指南

### 环境准备（WSL Ubuntu）

```bash
# 系统依赖
sudo apt update && sudo apt install -y \
    build-essential cmake protobuf-compiler \
    pkg-config libssl-dev git curl

# Rust 工具链
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
rustup default stable

# 克隆项目
git clone <project-url> ~/projects/gaussinfra-mvp
cd ~/projects/gaussinfra-mvp

# 初始化 submodule
git submodule update --init --recursive
```

### 构建

```bash
# 完整构建（首次较慢，约 10-20 分钟）
cargo build --release

# 只构建 framework（日常开发）
cargo build -p gaussinfra-framework
```

### 运行

```bash
# 1. 写入测试数据
cargo run -p gaussinfra-framework -- ingest --data-path ./data --num-rows 10000

# 2. 单机查询
cargo run -p gaussinfra-framework -- standalone --data-path ./data

# 3. 分布式模式（需要先分片数据）
# 终端 1
cargo run -p gaussinfra-framework -- scheduler --bind 0.0.0.0:50050
# 终端 2
cargo run -p gaussinfra-framework -- executor --scheduler 127.0.0.1:50050 --data-path ./data/shard1
# 终端 3
cargo run -p gaussinfra-framework -- executor --scheduler 127.0.0.1:50050 --data-path ./data/shard2
```

---

## 8. 验收标准

### 单机模式
- [ ] `cargo build` 编译通过（三个 submodule + framework）
- [ ] 写入 10,000 条测试数据到 Lance 表
- [ ] 标量查询：`SELECT * FROM data WHERE category = 'building' LIMIT 10`
- [ ] 向量查询：给定 128 维 query vector，返回 top-10 + `_distance`
- [ ] 混合查询：`category = 'building'` + 向量 KNN

### 分布式模式
- [ ] Scheduler + 2 Executor 正常启动
- [ ] 分布式标量查询返回合并结果
- [ ] 分布式向量查询返回全局 top-k

---

## 9. 实施顺序

```
Step 1: 创建项目骨架 + 添加 3 个 git submodule
Step 2: 配置 workspace Cargo.toml（path dependency + [patch.crates-io]）
Step 3: 先编译 lance + datafusion，确认 path dependency 正确
Step 4: 实现 storage.rs（Lance 读写）+ 测试数据写入
Step 5: 实现 query.rs（DataFusion 标量+向量查询）
Step 6: 串联 standalone 模式，跑通单机端到端
Step 7: Fork Ballista，修改其 Cargo.toml 指向 deps/datafusion（path dependency）
Step 8: 修复 Ballista 编译错误（DataFusion API 变更）
Step 9: 实现 cluster.rs（LancePhysicalCodec + Scheduler/Executor 封装）
Step 10: 串联分布式模式，跑通多节点查询
```

**Step 1-6 不依赖 Ballista，可立即开始。**
**Step 7-8 是最大风险点（Ballista 升级），可与 Step 4-6 并行推进。**

---

## 10. 给执行 Agent 的关键提醒

1. **版本对齐是编译通过的前提**：用 `[patch.crates-io]` 确保所有 datafusion-* 依赖都指向 `deps/datafusion/`，不能出现两份 DataFusion
2. **不要自己实现 KNN/向量检索**：用 Lance 提供的 Scanner API 和 `KNNVectorDistanceExec`
3. **先单机后分布式**：Step 1-6 先跑通再做 Step 7-10
4. **Ballista 升级如果卡住**：在 `cluster.rs` 中可以先用 Arrow Flight scatter-gather 替代，接口不变
5. **Lance 关键源码路径**：
   - `deps/lance/rust/lance/src/datafusion/` — DataFusion 集成
   - `deps/lance/rust/lance-datafusion/` — TableProvider、Catalog
   - `deps/lance/rust/lance/src/dataset/scanner.rs` — Scanner API（向量查询入口）
   - `deps/lance/rust/lance/src/io/exec/knn.rs` — KNN 执行算子
6. **Ballista 关键源码路径**：
   - `deps/ballista/ballista/core/` — 核心抽象
   - `deps/ballista/ballista/scheduler/` — 调度器
   - `deps/ballista/ballista/executor/` — 执行器
7. **编译很慢**（首次 10-20 分钟），开发迭代时用 `cargo build -p gaussinfra-framework` 增量编译
8. **framework 是薄层**：它只做组装，不做重逻辑。业务核心在三个 deps/ 组件里
