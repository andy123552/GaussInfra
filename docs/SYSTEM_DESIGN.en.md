Title:        GaussInfraMVP System Design  
Author:       GaussInfra Team / AI Copilot  
Status:       Draft  
Created:      2026-04-16  
Last Updated: 2026-04-16  
Reviewers:    Framework, Storage, Distributed Execution owners

# 1. Summary (TL;DR)

GaussInfraMVP is a source-level integration of Lance (storage), DataFusion (local query), and Ballista (distributed execution).  
The current implementation already supports ingest, standalone scalar/vector query, and feature-gated distributed SQL execution.  
The design goal is to establish a stable integration skeleton that can evolve into a production-oriented geospatial/vector analytical infrastructure.  
Near-term work is focused on reliability hardening, observability, and service decomposition (catalog/metadata/governance).  
If no further design evolution is done, integration debt and debugging cost will grow quickly as functionality expands.

# 2. Background and Motivation

Current state:

- A working Rust workspace with `crates/framework` as integration glue.
- Upstream components are consumed via `deps/` submodules.
- Baseline integration tests exist for standalone and distributed smoke paths.

Motivation:

- Validate Lance + DataFusion + Ballista interoperability with controlled code ownership.
- Build an extensible architecture where each concern (storage/query/distributed runtime) has a clear module boundary.
- Prepare for next-stage capabilities (catalog, metadata governance, production operation).

# 3. Goals and Non-Goals

| Goals | Non-Goals |
|---|---|
| Keep module boundaries explicit and maintainable | Build full production control plane in MVP |
| Support both standalone and distributed execution paths | Solve multi-tenant security/isolation completely in MVP |
| Preserve compatibility with upstream extension codec paths | Replace upstream engine internals |
| Provide reproducible test/debug path for incremental changes | Deliver full benchmark suite now |

# 4. Proposed Design

## 4.1 High-level architecture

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
        META["Metadata/Governance"]
        OBS["Observability Stack"]
    end

    F -. integration .-> CAT
    F -. integration .-> META
    F -. integration .-> OBS
```

## 4.2 Key components

- `main.rs`: mode dispatch and orchestration.
- `storage.rs`: Lance data IO boundary.
- `query.rs`: local SQL/vector query and distributed SQL client facade.
- `cluster.rs`: distributed process bootstrap and physical extension serde composition.
- `distributed_serde.rs`: logical/table-provider serializer-deserializer bridge for Lance provider transport.

## 4.3 Core workflow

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

## 4.4 Configuration and feature flags

- `distributed` Cargo feature controls Ballista-related dependencies and code paths.
- Runtime parameters are CLI-driven (`--data-path`, `--bind`, `--scheduler`, `--sql`, etc.).

# 5. Alternatives Considered

| Criteria | Option A (Chosen): Rust glue crate with feature-gated distributed path | Option B: Python orchestration around engines | Option C: C++ deep integration first |
|---|---|---|---|
| Complexity | Medium, controlled in one crate | Low initial, harder type-safe maintenance | High upfront |
| Performance | High potential, low overhead integration | Medium, extra boundary overhead | High potential |
| Cost | Medium | Low initial, medium long-term | High |
| Maintainability | Strong with clear module boundaries | Weak when logic scales | Strong but slower iteration initially |

Chosen rationale:

- Keeps performance and type safety.
- Aligns with future system-level infra implementation needs.
- Allows incremental hardening without rewriting language stack.

# 6. Cross-Cutting Concerns

- Security:
  - No full auth/authz layer yet; currently developer/trusted-environment model.
- Performance:
  - MVP supports vector + SQL paths; no production benchmark gate yet.
- Scalability:
  - Ballista distributed path exists; no autoscaling or scheduler HA yet.
- Reliability:
  - Smoke tests exist; broader chaos/failure injection not yet implemented.
- Observability:
  - Basic logging; no standardized metrics/traces dashboard yet.
- Backward compatibility:
  - Keep CLI flags and serializer-deserializer interfaces stable where possible.
- Cost:
  - Local/dev environment cost is low; production cost model TBD.

# 7. Implementation Plan

| Phase | Milestone | Description | Estimated Effort |
|---|---|---|---|
| 1 | MVP Stabilization | Complete docs, strengthen smoke tests, clean boundaries | 1-2 weeks |
| 2 | Reliability & Ops | Metrics/tracing/log structure, error taxonomy, runbook | 2-4 weeks |
| 3 | Catalog Integration | Introduce catalog service boundary and metadata API | 3-6 weeks |
| 4 | Production Path | Security, multi-tenant controls, deployment model | 6+ weeks |

Testing strategy:

- Unit tests for module logic where possible.
- Integration smoke tests for standalone and distributed runtime.
- Regression tests for serializer-deserializer compatibility.

Rollout and rollback:

- Rollout by feature flags and incremental command coverage.
- Rollback by reverting CLI mode additions and codec wiring changes.

# 8. Risks and Mitigations

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Upstream dependency API drift | Medium | High | Pin versions and isolate wrappers in dedicated modules |
| Distributed serde incompatibility after extension changes | Medium | High | Keep smoke tests for Lance external table path and add regression checks |
| Growing integration complexity in one crate | High | Medium | Enforce module boundaries and progressive service extraction |
| Weak observability slows incident response | Medium | Medium | Add metrics/logging conventions and runbooks in next phase |

# 9. Current Capability Snapshot

- Implemented:
  - Data ingest into Lance dataset.
  - Standalone SQL query using DataFusion.
  - Standalone vector search through Lance scanner.
  - Ballista scheduler/executor startup (feature-gated).
  - Distributed SQL submission via remote session.
  - Logical and physical extension serializer-deserializer integration path.
  - Standalone/distributed smoke tests.
- Not implemented yet:
  - Catalog service integration.
  - Production observability baseline.
  - Security hardening and multi-tenant policy.
  - HA deployment strategy and ops automation.

# 10. Prioritized TODO Backlog

P0:

- Define catalog interface and ownership boundary.
- Add stable metrics/tracing scaffold for scheduler/executor/query flows.
- Expand distributed failure-path tests.

P1:

- Add schema evolution and metadata governance hooks.
- Add workload-oriented benchmark suite.
- Introduce config file support in addition to CLI flags.

P2:

- Deployment templates for multi-node staging.
- Automated compatibility checks against upstream changes.

# 11. Open Questions

- Should catalog be integrated as in-process library first or external service first?
- What is the primary production SLO target for query latency and job completion?
- How strict should compatibility guarantees be for serializer-deserializer message evolution?
