# GaussInfra v2 架构设计

| | |
|---|---|
| **状态** | 草案(Draft) |
| **文档类型** | 权威架构规范(Authoritative architecture specification) |
| **取代** | v1 原型(Lance + DataFusion + Ballista 源码级集成) |
| **最后更新** | 2026-04-20 |
| **主要读者** | 实现工程师;AI 编码 Agent |

> 本文档是 v2 实现的唯一事实来源(source of truth)。文中定义的所有接口、承诺与范围边界均具约束力。任何偏离均需显式的决策记录。

---

## 目录

1. [概述](#1-概述)
2. [产品定位](#2-产品定位)
3. [部署形态](#3-部署形态)
4. [架构设计](#4-架构设计)
5. [Feature Roadmap](#5-feature-roadmap)
6. [开发计划](#6-开发计划)
7. [待决策问题](#7-待决策问题)
8. [附录](#8-附录)

---

## 1. 概述

GaussInfra v2 是面向数据工程、机器学习与平台团队的分布式多模 Data Infrastructure 系统,以可商用的 on-premise 产品形态交付。

- **阶段一(v1 目标):** 分布式**多模检索** —— 向量 ANN、全文检索(FTS)、标量过滤、混合重排(RRF)。
- **阶段二:** **多模分析** —— SQL、聚合、Join、DAG 执行。
- **策略:** 开源为骨(Lance、DataFusion、Substrait)+ 关键路径自研(检索 DSL parser、shard-aware fan-out 调度器、轻量 catalog、产品化层)。

---

## 2. 产品定位

### 2.1 目标用户

- 构建数据基础设施管线的数据工程师。
- 管理多模训练数据与检索的 ML 工程师。
- 为内部消费者运维共享检索基础设施的平台团队。

### 2.2 价值主张

一套统一的、分布式的、多模检索与分析底座,具备以下特性:

- 部署在客户自有基础设施(on-premise)。
- 通过 Lance 与 Arrow 与既有数据栈互通。
- 从仅检索(v1)演进到分析(v2),无需重写接口。

### 2.3 核心作业(Jobs-to-be-Done)

| 阶段 | 作业 | 范围 |
|---|---|---|
| 阶段一(v1) | 多模检索 | 向量 ANN · FTS · 标量过滤 · 混合重排(RRF) |
| 阶段二 | 多模分析 | SQL · 聚合 · Join · 基于 shuffle 的分布式执行 |

### 2.4 v1 范围之外

- 地理空间检索 —— 接口预留扩展位;实现推迟到 v2/v3。
- 多租户、RBAC、配额、审计、计费。
- SQL 入口 —— 推迟到阶段二。
- 实时流式写入 —— v1 仅支持批/增量。

---

## 3. 部署形态

```
                        ┌──────────────────────────┐
                        │   Client                  │
                        │  (SDK / gRPC / REST*)     │
                        │  Input: Retrieval DSL     │
                        └────────────┬──────────────┘
                                     │
                                     ▼
                        ┌──────────────────────────┐
                        │   Coordinator Node        │
                        │   ──────────────────      │
                        │   • DSL Parser            │
                        │   • Logical/Physical      │
                        │     Planner (DataFusion)  │
                        │   • Substrait Encoder     │
                        │   • TaskGraph Builder     │
                        │   • Fan-out Dispatcher    │
                        │   • Result Merger         │
                        │   • Catalog (embedded)    │
                        │                           │
                        │   v1: single instance     │
                        │   HA: deferred            │
                        └────────────┬──────────────┘
                                     │ gRPC
          ┌──────────────────────────┼──────────────────────────┐
          │                          │                          │
          ▼                          ▼                          ▼
  ┌───────────────┐          ┌───────────────┐          ┌───────────────┐
  │ Executor #1   │          │ Executor #2   │   ···    │ Executor #16+ │
  │ ────────────  │          │               │          │               │
  │ • Shard Mgr   │          │               │          │               │
  │ • Operator Rt │          │   ···         │          │    ···        │
  │ • Lance DS    │          │               │          │               │
  │ • Index Rt    │          │               │          │               │
  │               │          │               │          │               │
  │ 3 shards      │          │ 3 shards      │          │ 3 shards      │
  └───────┬───────┘          └───────┬───────┘          └───────┬───────┘
          │                          │                          │
          └──────────────────────────┼──────────────────────────┘
                                     │
                                     ▼
                        ┌──────────────────────────┐
                        │   Object Storage          │
                        │   (pluggable backend)     │
                        │   S3 / OSS / HDFS /       │
                        │   MinIO / Local FS        │
                        │   — Lance datasets        │
                        │   — Index files           │
                        └──────────────────────────┘
```

### 3.1 节点角色

**Coordinator(协调节点)**
- 查询规划、Substrait 编码、TaskGraph 构造、分发、结果归并。
- v1 内嵌 catalog 服务(单一二进制)。
- v1 单实例;HA 推迟到阶段二。

**Executor(执行节点)**
- 在本地驻留分片之上的算子运行时。
- 单节点典型承载 3 分片。
- 托管 Lance dataset 句柄与索引运行时。

**Object Storage(对象存储)**
- 可插拔后端抽象。
- 支持后端:S3、OSS(阿里云)、HDFS、MinIO、本地文件系统。
- 持有 Lance dataset 文件与索引产物。

### 3.2 客户端接入

| 维度 | v1 |
|---|---|
| 主协议 | gRPC |
| 主 SDK | Rust(Python 客户端规划中) |
| REST 网关 | 可选 —— 决策推迟 |
| 输入格式 | 基于 JSON 的检索 DSL(非 SQL) |

---

## 4. 架构设计

### 4.1 四平面视图

```
┌─────────────────────────────────────────────────────────────┐
│ Control Plane                                                │
│ Catalog:  tables · indexes · shards · routing · task state  │
│ v1:       embedded in coordinator                            │
│ Seam:     interface reserves extraction to standalone svc    │
└─────────────────────────────────────────────────────────────┘
                              ↕
┌─────────────────────────────────────────────────────────────┐
│ Coordination / Scheduling Plane                              │
│ Input:    Substrait Plan + shard topology (from catalog)    │
│ Output:   TaskGraph + dispatch decisions                     │
│ Phase 1:  shard-aware fan-out scheduler (self-research)      │
│ Phase 2:  Ballista stage-DAG scheduler (reserved)            │
└─────────────────────────────────────────────────────────────┘
                              ↕
┌─────────────────────────────────────────────────────────────┐
│ Execution Plane                                              │
│ Interface:    DataFusion ExecutionPlan trait                 │
│ Phase-1 ops:  VectorSearchExec · FtsSearchExec ·             │
│               FilterExec · RerankExec (RRF) · TopKMergeExec  │
│ Phase-2 ops:  TableScan · Aggregate · Join · Shuffle         │
│               (reserved, DataFusion-native)                  │
│ I/O contract: Arrow RecordBatch streams                      │
└─────────────────────────────────────────────────────────────┘
                              ↕
┌─────────────────────────────────────────────────────────────┐
│ Data Plane                                                   │
│ Storage format: Lance dataset + ANN + FTS indexes            │
│ Object storage: pluggable abstraction                        │
│ Backends:       S3 · OSS · HDFS · MinIO · local FS           │
└─────────────────────────────────────────────────────────────┘
```

### 4.2 技术策略

**策略立场:** 开源为骨 + 关键路径自研 + 自建产品化层。

**显式排除的方案:**

- 纯自研(零复用) —— 团队规模与时间窗口不支持。
- 纯薄包装 —— 商用产品差异化不足。

**分层策略:**

| 层 | 策略 | 理由 |
|---|---|---|
| 存储格式 | Lance(git submodule,源码级集成) | 多模列存格式;事实标准雏形 |
| 向量索引 | Lance 原生 IVF-PQ(on-disk) | 目标分片规模下唯一可行路径;排除内存型 HNSW |
| FTS 索引 | Lance FTS(主)→ Tantivy(备) | 待成熟度 spike(见 O-5) |
| 逻辑/物理计划 | 复用 DataFusion 框架 | `UserDefinedLogicalNode` + 自定义 `ExecutionPlan` 表达检索语义 |
| 表达式求值 | DataFusion | Filter 下推、scalar 函数、Arrow 原生 |
| Substrait 编码 | `datafusion-substrait` crate | 跨阶段的内容层 |
| 阶段一调度器 | 自研(~300 LoC + gRPC) | Shard-aware fan-out;Ballista 过重且 shard/partition 模型不匹配 |
| 阶段二调度器 | Ballista(预留) | 分析所需的 DAG + shuffle 语义 |
| DSL parser | 自研(~200 LoC) | JSON DSL → DataFusion LogicalPlan |
| 自定义算子 | 自写 | 包装 Lance API + 原创 rerank/topk 逻辑 |
| Catalog | 自研(轻量) | 嵌入式 KV + CRUD API;为独立服务化预留位 |
| 对象存储抽象 | 自研 / 复用现有 crate | 可插拔后端,匹配私有化部署多样性 |
| 部署/运维/可观测性 | 自研 | 核心产品化差异点 |

### 4.3 接口契约

两条边界契约用于解耦阶段一与阶段二,并支撑横向扩展。

#### 4.3.1 契约 A:协调 ↔ 执行 = `TaskNode`

```rust
pub struct TaskGraph {
    pub nodes: Vec<TaskNode>,
    pub edges: Vec<TaskEdge>,     // 真 DAG;不退化为 Vec
    pub result_node: TaskNodeId,
}

pub struct TaskNode {
    pub id: TaskNodeId,
    pub inputs: Vec<ChannelId>,
    pub output: ChannelId,
    pub locality_hint: Locality,   // PinnedToShard | PinnedToNode | Free
    pub stage_tag: StageTag,       // 为阶段二 DAG staging 预留
    pub op: SubstraitPlanFragment, // Substrait Relation 或 Extension
}

pub enum Locality {
    PinnedToShard(ShardId),
    PinnedToNode(NodeId),
    AnyWithData(DataHint),
    Free,
}
```

#### 4.3.2 契约 B:执行 ↔ 数据 = Arrow RecordBatch Stream

所有算子的输入与输出均为 `Stream<Item = Result<RecordBatch>>`。

- 算子无需关心数据来自本地 Lance 还是网络。
- 数据平面无需关心其消费方是检索还是分析。

#### 4.3.3 算子接口

```rust
#[async_trait]
pub trait Operator: Send + Sync {
    fn kind(&self) -> OperatorKind;
    async fn execute(
        &self,
        inputs: Vec<RecordBatchStream>,
        ctx: OperatorContext,
    ) -> Result<RecordBatchStream>;
}

pub type RecordBatchStream =
    Pin<Box<dyn Stream<Item = Result<RecordBatch>> + Send>>;
```

#### 4.3.4 协调器接口

```rust
#[async_trait]
pub trait QueryCoordinator: Send + Sync {
    async fn submit(&self, req: LogicalRequest, ctx: QueryContext) -> Result<QueryId>;
    async fn plan(&self, qid: QueryId) -> Result<TaskGraph>;
    async fn execute(&self, qid: QueryId) -> Result<ResultStream>;
    async fn status(&self, qid: QueryId) -> Result<QueryStatus>;
    async fn cancel(&self, qid: QueryId) -> Result<()>;
}
```

#### 4.3.5 可归并性

```rust
pub trait Mergeable {
    type Partial: Send;
    type Final;
    fn merge(partials: Vec<Self::Partial>) -> Self::Final;
}
```

`TopKMergeExec`、`AggregateExec` 及其他 reducer 实现该 trait。协调器通过 trait 组合归并,而非依赖算子专属代码路径。

### 4.4 查询流水线

#### 4.4.1 阶段一 —— 检索

```
JSON DSL Request
  └─▶ self-research parser (~200 LoC)
       └─▶ LogicalRetrievalRequest
            └─▶ DataFusion LogicalPlan (UserDefinedLogicalNode for retrieval ops)
                 └─▶ DataFusion PhysicalPlan (custom ExecutionPlan for each op)
                      └─▶ datafusion-substrait producer
                           └─▶ Substrait Plan
                                └─▶ Coordinator fragmenter
                                     (catalog → shard topology →
                                      slice per shard, attach
                                      locality_hint + stage_tag)
                                     └─▶ TaskGraph
                                          └─▶ gRPC fan-out dispatch
                                               └─▶ Executor:
                                                    OperatorRegistry lookup
                                                    → Operator::execute()
                                                    → RecordBatchStream back
                                                         └─▶ Coordinator:
                                                              TopKMergeExec
                                                              → final stream → client
```

#### 4.4.2 阶段二 —— 分析(预留)

```
SQL query
  └─▶ DataFusion SQL parser + optimizer
       └─▶ DataFusion PhysicalPlan
            └─▶ datafusion-substrait producer
                 └─▶ Substrait Plan
                      └─▶ Ballista fragmenter (stage DAG + shuffle)
                           └─▶ TaskGraph
                                └─▶ Ballista dispatch
                                     └─▶ Executors (shared operator registry)
                                          → shuffle + merge
                                          → final result
```

### 4.5 架构承诺

以下承诺为**接口级、day-1 强制**,以保证阶段二的横向扩展与空间检索扩展无需重写接口落地。Code Review 必须强制守住。实现可以最小化;接口绝不妥协。

| # | 承诺 | 守住方式 |
|---|---|---|
| 1 | TaskGraph 是真 DAG | `TaskGraph { nodes, edges }` —— 永不退化为 `Vec<Task>` |
| 2 | Partial 结果可归并性显式表达 | `Mergeable` trait + 关联类型 |
| 3 | 算子参数强类型 | 不允许 `serde_json::Value` / `Any` 兜底 |
| 4 | I/O 统一为 Arrow RecordBatch Stream | `Operator::execute(Vec<RecordBatchStream>) -> RecordBatchStream` |
| 5 | Locality hint 是 day-1 关切 | `TaskNode.locality_hint` 存在并在路由中被遵守 |
| 6 | 接口为空间扩展预留位 | `ext:gauss/spatial_*` 命名空间预留;索引类型 enum 开放;filter 表达式可扩展;schema 支持几何类型 |

### 4.6 技术栈

| 组件 | 技术 | 版本目标 |
|---|---|---|
| 主语言 | Rust | 1.75+ |
| 存储格式 | Lance(git submodule) | 跟随上游 `main` |
| 查询框架 | DataFusion(git submodule) | 跟随上游 `main` |
| 阶段二调度器(预留) | Ballista | — |
| Substrait 序列化 | `datafusion-substrait` | 与 DataFusion 版本对齐 |
| 全文检索 | Lance FTS / Tantivy | 待 spike(O-5) |
| 嵌入式 KV(catalog) | sled / rocksdb / sqlite | 待定(O-6) |
| gRPC | `tonic` | 最新稳定版 |
| 异步运行时 | `tokio` | 最新稳定版 |
| CPU 并行 | `rayon` | 最新稳定版 |
| 序列化 | `prost`(protobuf)、Arrow Flight | — |

---

## 5. Feature Roadmap

### 5.1 v1 —— 分布式多模检索

**目标:** 架构完整、可用最小化的分布式系统 —— 不是玩具,也不是成品。

**必须有:**

- 多节点部署:协调器 + 两个或更多执行节点(demo)→ 16+ 执行节点(目标)
- 静态分片 + fan-out / fan-in
- 真实 gRPC 传输层
- 基础故障处理:节点宕机 → 查询干净失败,不 hang
- 1 亿 – 10 亿数据规模端到端
- 多模检索:向量 ANN + FTS + 标量过滤 + 混合重排(RRF)
- 嵌入式 catalog,保留未来抽离的接缝
- JSON 检索 DSL 输入
- 基础可观测性:metrics 与 tracing
- 部署工具:Helm chart 或脚本化安装器
- Rust SDK

**v1 推迟项:**

- 副本 / 只读副本
- 动态再均衡 / 在线 resharding / 自动扩缩容
- 多级缓存
- 高级分片策略
- 100 亿+ 规模优化
- SQL 输入
- 地理空间检索
- 多租户 / RBAC / 鉴权
- 审计、计费

### 5.2 v2 —— 多模分析

- SQL 入口(DataFusion SQL parser)
- 完整 DataFusion 优化器
- 通过 Ballista 实现基于 stage 的分布式执行
- 分析算子:Aggregate、Join、Shuffle 等
- 鉴权与 RBAC 基础
- 协调器 HA
- 如需要,catalog 抽离为独立服务

### 5.3 v3 —— 扩展能力

- 地理空间检索:空间索引、`SpatialFilter`、空间 Substrait 扩展
- 多租户与隔离
- 配额与计费
- 跨集群复制
- 高级可观测性与分布式 tracing
- Iceberg / Lakehouse 互通

---

## 6. 开发计划

本节列举**做什么**与**做的顺序**。规模、人员配置与日程不在本文档范围内。

### 6.1 工作流(做什么)

| # | 工作流 | 范围 |
|---|---|---|
| W1 | 控制平面(Catalog) | 数据模型、嵌入式 KV 封装、CRUD API、测试 |
| W2 | DSL Parser + Plan 节点 | JSON DSL → DataFusion LogicalPlan;UserDefinedLogicalNode + ExecutionPlan 实现 |
| W3 | 检索算子 | VectorSearchExec、FtsSearchExec、FilterExec、RerankExec、TopKMergeExec |
| W4 | 调度层 | Shard-aware fan-out、gRPC 分发、归并、故障处理 |
| W5 | 数据平面适配 | Lance 集成、对象存储抽象、索引管理 |
| W6 | Substrait Extension | `ext:gauss/*` protobuf schema |
| W7 | 运维 / 部署 / 可观测性 | Helm 或脚本、metrics、tracing、logging、CI/CD |
| W8 | 测试 / QA / Benchmark | 集成测试 harness、benchmark 套件 |
| W9 | 文档 / SDK | 开发文档、Rust SDK、Python 客户端、部署文档 |

### 6.2 里程碑(顺序)

| 里程碑 | 交付 |
|---|---|
| **M0 alpha** | 最小集群(协调器 + 2-4 执行节点)端到端分布式检索可演示 |
| **M1 beta** | 16 节点集群上的分布式检索;基础可观测性 |
| **M2 rc** | 更大规模验证;关键路径自研优化;Helm + SDK |
| **M3 GA** | 商用就绪;鉴权基础;首个 POC 客户 |

---

## 7. 待决策问题

### 7.1 关键 —— 实现早期必须解决

| # | 问题 | 影响 |
|---|---|---|
| O-1 | 写入路径:ingest、upsert、delete、reindex | 定义执行节点与协调节点职责的"另一半" |
| O-2 | 分片策略与分片 key:hash、range、tenant、自定义 | Catalog 数据模型与路由逻辑 |
| O-3 | 数据模型与 schema:多模列与索引声明 | 第一层用户可见 schema |
| O-4 | 协调器 HA:v1 单实例可接受吗? | 决定 catalog 是否需 day-1 抽离独立服务 |
| O-5 | Lance FTS 成熟度 spike | 决定使用 Lance FTS 还是回退 Tantivy |
| O-6 | 嵌入式 KV 选型:sled / rocksdb / sqlite | 运维特征与依赖体积 |
| O-7 | DSL 具体 schema 与版本化 | 第一层用户可见 API |

### 7.2 重要 —— 实现过程中解决

| # | 问题 | 影响 |
|---|---|---|
| O-8 | Substrait Extension schema(`ext:gauss/*` 参数 protobuf) | 算子接口稳定性 |
| O-9 | 算子注册机制(Extension URI → factory) | 可扩展性 |
| O-10 | gRPC 分发协议细节(unary vs streaming、protobuf 形态) | 传输层效率 |
| O-11 | 版本与一致性语义(snapshot 隔离、读写可见性) | 用户预期 |
| O-12 | 失败与重试语义(v1 无副本场景下的分片丢失行为) | 必须明确告知客户 |
| O-13 | 测试基础设施(分布式 harness、故障注入) | 质量保障 |
| O-14 | 可观测性栈(Prometheus、OpenTelemetry) | 最小可观测集 |

### 7.3 未来 —— 下一阶段前解决

| # | 问题 | 影响 |
|---|---|---|
| O-15 | 地理空间扩展策略(fork Lance、外挂空间库、geohash 妥协) | v2/v3 能力规划 |
| O-16 | 阶段二 Ballista 集成 vs 自研调度扩展 | 阶段二执行路径 |
| O-17 | 阶段二 SQL 入口的时点与范围 | 阶段二用户界面 |
| O-18 | 多租户模型(namespace、per-tenant 集群、资源配额) | 阶段三能力 |
| O-19 | Iceberg / Lakehouse 互通策略 | 分析生态集成 |
| O-20 | 协调器 HA 设计(主备、Raft、外部协调服务) | 生产化加固 |

---

## 8. 附录

### 8.1 术语

| 术语 | 含义 |
|---|---|
| Shard(分片) | 由 catalog 管理的持久化数据分区 |
| Partition(分区) | DataFusion / Arrow 意义上的运行时数据子集;与 shard 不同 |
| TaskGraph | 由 TaskNode 构成的、形成分布式查询计划的 DAG |
| TaskNode | 携带 Substrait 计划片段与调度元数据的执行单元 |
| Substrait Extension | 在 Substrait 标准 Relation 之外定义的自定义算子或函数 |
| Coordinator | 负责规划、分发与归并的节点 |
| Executor | 负责在本地驻留分片上执行算子的节点 |
| DSL | v1 客户端使用的基于 JSON 的检索请求语言 |
| RRF | Reciprocal Rank Fusion,混合排序方法 |

### 8.2 参考实现(供学习)

| 领域 | 参考 |
|---|---|
| 检索计划模型 | Milvus `planpb`(`internal/proto/plan/plan.proto`) |
| Rust 计划模型 | DataFusion `LogicalPlan` / `ExecutionPlan` |
| Substrait round-trip | `datafusion-substrait` consumer/producer |
| 分布式计划切分 | Ballista(`ballista/core/src/execution_plans/`、`ballista/scheduler/`) |
| DAG 调度基础 | Apache Spark DAGScheduler |
| 基于 stage 的分布式执行 | Presto/Trino `PlanFragmenter` |
| 检索原生分发 | Milvus `querycoordv2` · Vespa `container-search` |

### 8.3 推导说明

本文档由一次架构设计会话整理而成,议题覆盖产品定位、build-vs-buy 策略、规模目标、SLO 约束、四平面分解、接口契约、Substrait 引入、自研与 DataFusion/Ballista 复用之间的分工,以及空间检索范围。

---

*文档结束。*
