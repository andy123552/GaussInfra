# GaussInfra v2 Architecture Design

| | |
|---|---|
| **Status** | Draft |
| **Document Type** | Authoritative architecture specification |
| **Supersedes** | v1 prototype (source-level integration of Lance + DataFusion + Ballista) |
| **Last Updated** | 2026-04-20 |
| **Primary Audience** | Implementation engineers; AI coding agents |

> This document is the source of truth for v2 implementation. All interfaces, commitments, and scope boundaries defined herein are binding. Deviations require an explicit decision record.

---

## Table of Contents

1. [Summary](#1-summary)
2. [Product Positioning](#2-product-positioning)
3. [Deployment Topology](#3-deployment-topology)
4. [Architectural Design](#4-architectural-design)
5. [Feature Roadmap](#5-feature-roadmap)
6. [Development Plan](#6-development-plan)
7. [Open Decisions](#7-open-decisions)
8. [Appendix](#8-appendix)

---

## 1. Summary

GaussInfra v2 is a distributed, multi-modal Data Infrastructure system for data engineering, machine-learning, and platform teams. It is delivered as a commercial on-premise product.

- **Phase 1 (v1 target):** Distributed multi-modal **retrieval** — vector ANN, full-text search (FTS), scalar filter, hybrid rerank (RRF).
- **Phase 2:** Multi-modal **analytics** — SQL, aggregations, joins, DAG execution.
- **Strategy:** Open-source backbone (Lance, DataFusion, Substrait) with self-research on critical paths (retrieval DSL parser, shard-aware fan-out scheduler, thin catalog, productization layer).

---

## 2. Product Positioning

### 2.1 Target Users

- Data engineers building data infrastructure pipelines.
- Machine-learning engineers managing multi-modal training data and retrieval.
- Platform teams operating shared retrieval infrastructure for internal consumers.

### 2.2 Value Proposition

A unified, distributed, multi-modal retrieval and analytics substrate that:

- Deploys on customer-owned infrastructure (on-premise).
- Interoperates with existing data stacks via Lance and Arrow.
- Grows from retrieval-only (v1) to analytics (v2) without interface rewrites.

### 2.3 Jobs-to-be-Done

| Phase | Job | Scope |
|---|---|---|
| Phase 1 (v1) | Multi-modal retrieval | Vector ANN · FTS · scalar filter · hybrid rerank (RRF) |
| Phase 2 | Multi-modal analytics | SQL · aggregation · join · shuffle-based distributed execution |

### 2.4 Out of Scope (v1)

- Geo-spatial retrieval — interface reserves an extension seat; implementation deferred to v2/v3.
- Multi-tenancy, RBAC, quotas, audit logs, billing.
- SQL entry point — deferred to Phase 2.
- Real-time streaming ingest — batch/incremental only in v1.

---

## 3. Deployment Topology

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
  │ 128c/512G/NVMe│          │               │          │               │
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

### 3.1 Node Roles

**Coordinator**
- Query planning, Substrait encoding, TaskGraph construction, dispatch, result merging.
- Catalog service embedded in v1 (single binary).
- Single instance in v1; HA deferred to Phase 2.

**Executor**
- Operator runtime over locally-resident shards.
- Three shards per node (typical).
- Hosts Lance dataset handles and index runtime.

**Object Storage**
- Pluggable backend abstraction.
- Supported backends: S3, OSS (Aliyun), HDFS, MinIO, local filesystem.
- Holds Lance dataset files and index artifacts.

### 3.2 Client Access

| Dimension | v1 |
|---|---|
| Primary protocol | gRPC |
| Primary SDK | Rust (Python client planned) |
| REST gateway | Optional — decision deferred |
| Input format | JSON-based retrieval DSL (not SQL) |

---

## 4. Architectural Design

### 4.1 Four-Plane View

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

### 4.2 Technology Strategy

**Strategic stance:** Open-source backbone + self-research on critical paths + self-built productization.

**Explicitly rejected approaches:**

- Pure in-house (nothing reused) — team size and timeline do not support it.
- Pure thin-wrapper — insufficient differentiation for a commercial product.

**Layered strategy:**

| Layer | Strategy | Rationale |
|---|---|---|
| Storage format | Lance (git submodule, source-level integration) | Multi-modal columnar format; emerging de-facto standard |
| Vector index | Lance native IVF-PQ (on-disk) | Only feasible path at target shard sizes; memory HNSW excluded |
| FTS index | Lance FTS (primary) → Tantivy (fallback) | Pending maturity spike (see O-5) |
| Logical / physical plan | DataFusion framework reuse | `UserDefinedLogicalNode` + custom `ExecutionPlan` encode retrieval semantics |
| Expression evaluation | DataFusion | Filter pushdown, scalar functions, Arrow-native |
| Substrait encoding | `datafusion-substrait` crate | Cross-phase content layer |
| Phase-1 scheduler | Self-research (~300 LoC + gRPC) | Shard-aware fan-out; Ballista is overkill and has shard/partition mismatch |
| Phase-2 scheduler | Ballista (reserved) | DAG + shuffle semantics for analytics |
| DSL parser | Self-research (~200 LoC) | JSON DSL → DataFusion LogicalPlan |
| Custom operators | Self-written | Wrapping Lance APIs + original rerank/topk logic |
| Catalog | Self-research (thin) | Embedded KV + CRUD API; seat reserved for standalone service |
| Object storage abstraction | Self-research / existing crates | Pluggable backend to meet private-deployment diversity |
| Deployment / ops / observability | Self-research | Core productization differentiator |

### 4.3 Interface Contracts

Two boundary contracts decouple Phase 1 from Phase 2 and survive scale-out.

#### 4.3.1 Contract A: Coordination ↔ Execution = `TaskNode`

```rust
pub struct TaskGraph {
    pub nodes: Vec<TaskNode>,
    pub edges: Vec<TaskEdge>,     // true DAG; never collapsed to Vec
    pub result_node: TaskNodeId,
}

pub struct TaskNode {
    pub id: TaskNodeId,
    pub inputs: Vec<ChannelId>,
    pub output: ChannelId,
    pub locality_hint: Locality,   // PinnedToShard | PinnedToNode | Free
    pub stage_tag: StageTag,       // reserved for Phase-2 DAG staging
    pub op: SubstraitPlanFragment, // Substrait Relation or Extension
}

pub enum Locality {
    PinnedToShard(ShardId),
    PinnedToNode(NodeId),
    AnyWithData(DataHint),
    Free,
}
```

#### 4.3.2 Contract B: Execution ↔ Data = Arrow RecordBatch Stream

All operator inputs and outputs are `Stream<Item = Result<RecordBatch>>`.

- Operators are agnostic to whether data comes from local Lance or from the network.
- The data plane is agnostic to whether its consumer is retrieval or analytics.

#### 4.3.3 Operator Interface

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

#### 4.3.4 Coordinator Interface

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

#### 4.3.5 Mergeability

```rust
pub trait Mergeable {
    type Partial: Send;
    type Final;
    fn merge(partials: Vec<Self::Partial>) -> Self::Final;
}
```

`TopKMergeExec`, `AggregateExec`, and other reducers implement this trait. The coordinator composes merges via the trait rather than via operator-specific code paths.

### 4.4 Query Flow Pipelines

#### 4.4.1 Phase 1 — Retrieval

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

#### 4.4.2 Phase 2 — Analytics (reserved)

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

### 4.5 Architectural Commitments

The following commitments are **interface-level, enforced day-1**, so that Phase 2 scale-out and spatial extensions can land without interface rewrites. Code review must enforce these. Implementations may be minimal; interfaces must not compromise.

| # | Commitment | Enforcement |
|---|---|---|
| 1 | TaskGraph is a true DAG | `TaskGraph { nodes, edges }` — never a `Vec<Task>` |
| 2 | Partial-result mergeability is explicit | `Mergeable` trait with associated types |
| 3 | Operator parameters are strongly typed | No `serde_json::Value` / `Any` fallback |
| 4 | I/O unified as Arrow RecordBatch stream | `Operator::execute(Vec<RecordBatchStream>) -> RecordBatchStream` |
| 5 | Locality hint is a day-1 concern | `TaskNode.locality_hint` present and honored in routing |
| 6 | Interface reserves seat for spatial extension | `ext:gauss/spatial_*` namespace reserved; open-ended index-type enum; filter expression extensibility; schema supports geometric types |

### 4.6 Technology Stack

| Component | Technology | Version Target |
|---|---|---|
| Primary language | Rust | 1.75+ |
| Storage format | Lance (git submodule) | Track upstream `main` |
| Query framework | DataFusion (git submodule) | Track upstream `main` |
| Phase-2 scheduler (reserved) | Ballista | — |
| Substrait serialization | `datafusion-substrait` | Matches DataFusion version |
| Full-text search | Lance FTS / Tantivy | Pending spike (O-5) |
| Embedded KV (catalog) | sled / rocksdb / sqlite | TBD (O-6) |
| gRPC | `tonic` | Latest stable |
| Async runtime | `tokio` | Latest stable |
| CPU parallelism | `rayon` | Latest stable |
| Serialization | `prost` (protobuf), Arrow Flight | — |

---

## 5. Feature Roadmap

### 5.1 v1 — Distributed Multi-modal Retrieval

**Target:** architecturally complete minimum-viable distributed system — not a toy, not a finished product.

**Must have:**

- Multi-node deployment: coordinator + two-or-more executor nodes (demo) → 16+ executors (target)
- Static sharding with fan-out / fan-in
- Real gRPC transport layer
- Basic failure handling: node-down → query fails cleanly, no hang
- 100M–1B data scale end-to-end
- Multi-modal retrieval: vector ANN + FTS + scalar filter + hybrid rerank (RRF)
- Embedded catalog with future extraction seam
- JSON retrieval DSL input
- Basic observability: metrics and tracing
- Deployment tooling: Helm chart or scripted installers
- Rust SDK

**Deferred from v1:**

- Replicas / read replicas
- Dynamic rebalancing / online resharding / auto-scaling
- Multi-level caching
- Advanced sharding strategies
- 10B+ scale optimization
- SQL input
- Geo-spatial retrieval
- Multi-tenancy / RBAC / auth
- Audit logs, billing

### 5.2 v2 — Multi-modal Analytics

- SQL entry point (DataFusion SQL parser)
- Full DataFusion optimizer
- Stage-based distributed execution via Ballista
- Analytical operators: Aggregate, Join, Shuffle, etc.
- Auth and RBAC groundwork
- Coordinator HA
- Catalog extracted to standalone service if needed

### 5.3 v3 — Extended Capabilities

- Geo-spatial retrieval: spatial indexes, `SpatialFilter`, spatial Substrait extensions
- Multi-tenancy and isolation
- Quota and billing
- Cross-cluster replication
- Advanced observability and distributed tracing
- Iceberg / Lakehouse interoperability

---

## 6. Development Plan

This section enumerates **what** to build and **in what order**. Sizing, staffing, and scheduling are out of scope for this document.

### 6.1 Workstreams (what to build)

| # | Workstream | Scope |
|---|---|---|
| W1 | Control Plane (Catalog) | Data model, embedded KV wrapper, CRUD API, tests |
| W2 | DSL Parser + Plan Nodes | JSON DSL → DataFusion LogicalPlan; UserDefinedLogicalNode + ExecutionPlan impls |
| W3 | Retrieval Operators | VectorSearchExec, FtsSearchExec, FilterExec, RerankExec, TopKMergeExec |
| W4 | Scheduling Layer | Shard-aware fan-out, gRPC dispatch, merger, fault handling |
| W5 | Data Plane Adapters | Lance integration, object-storage abstraction, index management |
| W6 | Substrait Extensions | `ext:gauss/*` protobuf schemas |
| W7 | Ops / Deployment / Observability | Helm or scripts, metrics, tracing, logging, CI/CD |
| W8 | Testing / QA / Benchmark | Integration test harness, benchmark suite |
| W9 | Documentation / SDK | Developer docs, Rust SDK, Python client, deployment docs |

### 6.2 Milestones (the order)

| Milestone | Deliverable |
|---|---|
| **M0 alpha** | End-to-end distributed retrieval demonstrable on a minimum cluster (coordinator + 2–4 executors) |
| **M1 beta** | Distributed retrieval on a 16-node cluster; basic observability |
| **M2 rc** | Larger-scale validation; critical-path self-research optimization; Helm + SDK |
| **M3 GA** | Commercial readiness; auth groundwork; first POC customer |

---

## 7. Open Decisions

### 7.1 Critical — resolve before or during early implementation

| # | Question | Impact |
|---|---|---|
| O-1 | Write path: ingest, upsert, delete, reindex | Defines the "other half" of executor and coordinator responsibilities |
| O-2 | Sharding strategy and shard key: hash, range, tenant, custom | Catalog data model and routing logic |
| O-3 | Data model and schema: multi-modal column and index declaration | First user-visible schema surface |
| O-4 | Coordinator HA: single-instance acceptable for v1? | Whether catalog must be extracted to a separate service day-1 |
| O-5 | Lance FTS maturity spike | Gate: use Lance FTS or fall back to Tantivy |
| O-6 | Embedded KV choice: sled / rocksdb / sqlite | Operational profile and dependency footprint |
| O-7 | DSL concrete schema and versioning | First user-visible API |

### 7.2 Important — resolve during implementation

| # | Question | Impact |
|---|---|---|
| O-8 | Substrait Extension schemas (`ext:gauss/*` parameter protobufs) | Interface stability for operators |
| O-9 | Operator registration mechanism (Extension URI → factory) | Extensibility |
| O-10 | gRPC dispatch protocol details (unary vs streaming, protobuf shapes) | Transport-layer efficiency |
| O-11 | Version and consistency semantics (snapshot isolation, read-after-write) | User expectations |
| O-12 | Failure and retry semantics (shard-loss behavior in no-replica v1) | Must be explicitly communicated to customers |
| O-13 | Test infrastructure (distributed harness, fault injection) | Quality posture |
| O-14 | Observability stack (Prometheus, OpenTelemetry) | Minimum observability set |

### 7.3 Future — resolve before next phase

| # | Question | Impact |
|---|---|---|
| O-15 | Geo-spatial extension strategy (fork Lance, external spatial library, geohash workaround) | v2/v3 capability planning |
| O-16 | Ballista integration vs self-scheduler extension for Phase 2 | Phase-2 execution path |
| O-17 | SQL entry point timing and scope for Phase 2 | Phase-2 user interface |
| O-18 | Multi-tenancy model (namespace, per-tenant cluster, resource quota) | Phase-3 capability |
| O-19 | Iceberg / Lakehouse interop strategy | Analytics ecosystem integration |
| O-20 | Coordinator HA design (active/passive, Raft, external coordinator) | Production hardening |

---

## 8. Appendix

### 8.1 Terminology

| Term | Meaning |
|---|---|
| Shard | Persistent data partition managed by the catalog |
| Partition | Runtime data subset in the DataFusion/Arrow sense; distinct from shard |
| TaskGraph | DAG of TaskNodes forming a distributed query plan |
| TaskNode | Execution unit carrying a Substrait plan fragment and scheduling metadata |
| Substrait Extension | Custom operator or function defined outside the Substrait standard Relations |
| Coordinator | Node responsible for planning, dispatch, and merging |
| Executor | Node responsible for operator execution on locally-resident shards |
| DSL | JSON-based retrieval request language used by v1 clients |
| RRF | Reciprocal Rank Fusion, the hybrid ranking method |

### 8.2 Reference Implementations (for study)

| Area | Reference |
|---|---|
| Retrieval plan model | Milvus `planpb` (`internal/proto/plan/plan.proto`) |
| Rust plan model | DataFusion `LogicalPlan` / `ExecutionPlan` |
| Substrait round-trip | `datafusion-substrait` consumer/producer |
| Distributed plan fragmentation | Ballista (`ballista/core/src/execution_plans/`, `ballista/scheduler/`) |
| DAG scheduling fundamentals | Apache Spark DAGScheduler |
| Stage-based distributed execution | Presto/Trino `PlanFragmenter` |
| Retrieval-native dispatch | Milvus `querycoordv2` · Vespa `container-search` |

### 8.3 Derivation Notes

This document was synthesized from an architectural-design session covering product positioning, build-vs-buy strategy, scale targets, SLO constraints, four-plane decomposition, interface contracts, Substrait adoption, the split between self-research and DataFusion/Ballista reuse, and spatial-retrieval scope.

---

*End of document.*
