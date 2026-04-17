Title:        GaussInfra System Design
Author:       GaussInfra Team / AI Copilot
Status:       Draft
Created:      2026-04-16
Last Updated: 2026-04-17
Reviewers:    Framework, Storage, Distributed Execution owners

# 1. Summary

GaussInfra is a source-level integration of Lance, DataFusion, and Ballista.

The current implementation already supports:

- ingest into Lance datasets
- standalone SQL query
- standalone vector search
- feature-gated distributed SQL execution
- integration smoke tests for standalone and distributed paths

The design goal is to establish a stable integration skeleton that can evolve into a production-oriented analytical infrastructure without hiding upstream engine boundaries.

# 2. Background and Motivation

Current state:

- a working Rust workspace with `crates/framework` as the first-party integration crate
- upstream engines consumed via `deps/` submodules
- baseline integration tests for standalone and distributed smoke paths

Motivation:

- validate Lance plus DataFusion plus Ballista interoperability with controlled code ownership
- keep storage, query, and distributed runtime boundaries explicit
- prepare for next-stage capabilities such as catalog, metadata governance, and observability

# 3. Goals and Non-Goals

| Goals | Non-Goals |
|---|---|
| Keep module boundaries explicit and maintainable | Build a full production control plane in the current prototype |
| Support both standalone and distributed execution paths | Solve multi-tenant security and isolation completely right now |
| Preserve compatibility with upstream extension codec paths | Replace upstream engine internals |
| Provide reproducible test and debug paths | Deliver a full benchmark suite immediately |

# 4. Proposed Design

## 4.1 High-level Architecture

```mermaid
flowchart LR
    U["User / Script"] --> CLI["framework CLI"]
    CLI --> F["gaussinfra-framework"]

    F --> ST["storage.rs"]
    F --> Q["query.rs"]
    F --> C["cluster.rs"]
    F --> S["distributed_serde.rs"]

    ST --> L["Lance Dataset"]
    Q --> DF["DataFusion"]
    C --> B["Ballista Scheduler/Executor"]
    S --> B

    subgraph Future["Planned Next Layer"]
        CAT["Catalog Service"]
        META["Metadata / Governance"]
        OBS["Observability Stack"]
    end

    F -. integration .-> CAT
    F -. integration .-> META
    F -. integration .-> OBS
```

## 4.2 Key Components

- `main.rs`: CLI mode dispatch and orchestration
- `storage.rs`: Lance read/write boundary and table provider conversion
- `query.rs`: standalone SQL, vector search, distributed SQL client facade
- `cluster.rs`: scheduler/executor bootstrap and physical extension serde composition
- `distributed_serde.rs`: logical and table-provider serde bridge for Lance provider transport

## 4.3 Core Workflow

```mermaid
sequenceDiagram
    participant User
    participant CLI as main.rs
    participant Framework as query/cluster/storage
    participant Engines as Lance/DataFusion/Ballista

    User->>CLI: ingest / standalone / scheduler / executor / distributed-query
    CLI->>Framework: call mode-specific API
    Framework->>Engines: execute storage/query/distributed task
    Engines-->>Framework: results/errors
    Framework-->>CLI: batches/status
    CLI-->>User: outcome
```

## 4.4 Configuration and Feature Flags

- `distributed` Cargo feature controls Ballista-related dependencies and code paths
- runtime parameters are CLI-driven through flags such as `--data-path`, `--bind`, `--scheduler`, `--sql`

# 5. Alternatives Considered

| Criteria | Option A: Rust integration crate | Option B: Python orchestration | Option C: C++ deep integration first |
|---|---|---|---|
| Complexity | Medium, controlled in one crate | Low initial, weaker long-term maintenance | High upfront |
| Performance | High potential, low overhead | Medium | High potential |
| Cost | Medium | Low initial, medium later | High |
| Maintainability | Strong with explicit module boundaries | Weak when logic scales | Strong but slower iteration |

Chosen rationale:

- keeps performance and type safety
- aligns with future infra-oriented implementation
- allows incremental hardening without rewriting language stack

# 6. Cross-Cutting Concerns

- Security: currently trusted-environment and developer-oriented
- Performance: prototype supports vector plus SQL paths, but no benchmark gate yet
- Scalability: distributed path exists, but no autoscaling or HA scheduler yet
- Reliability: smoke tests exist, but broader fault injection is still missing
- Observability: basic logging only, no standardized metrics or tracing stack yet
- Compatibility: serializer-deserializer boundaries should remain stable where practical

# 7. Implementation Plan

| Phase | Milestone | Description |
|---|---|---|
| 1 | Prototype stabilization | strengthen docs, tests, and module boundaries |
| 2 | Reliability and ops | metrics, tracing, error taxonomy, runbooks |
| 3 | Catalog integration | introduce catalog service boundary and metadata APIs |
| 4 | Production path | security, multi-tenant controls, deployment model |

Testing strategy:

- unit tests where the module boundary is narrow enough
- integration smoke tests for standalone and distributed flows
- regression tests for logical and physical serde compatibility

# 8. Risks and Mitigations

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Upstream dependency API drift | Medium | High | Pin versions and isolate wrappers |
| Distributed serde incompatibility | Medium | High | Keep distributed smoke tests for Lance external table path |
| Integration complexity grows in one crate | High | Medium | Enforce module boundaries and extract only when needed |
| Weak observability slows debugging | Medium | Medium | Add metrics, logs, and runbooks in the next phase |

# 9. Current Capability Snapshot

- Implemented:
  - Data ingest into Lance datasets
  - Standalone SQL query using DataFusion
  - Standalone vector search through Lance scanner
  - Ballista scheduler and executor startup behind feature gate
  - Distributed SQL submission via remote session
  - Logical and physical extension serde integration path
  - Standalone and distributed smoke tests
- Not implemented yet:
  - Catalog service integration
  - Production observability baseline
  - Security hardening and multi-tenant policy
  - HA deployment strategy and ops automation

# 10. Open Questions

- should catalog start as an in-process library or external service
- what compatibility guarantees are required for serde message evolution
- how much shared test coverage can exist between standalone and distributed paths
