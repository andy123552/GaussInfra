# Developer Guide

This guide is code-first. It focuses on architecture, call relationships, and extension points in the current repository.

## 1. Architecture at a Glance

```mermaid
flowchart LR
    CLI["framework CLI (main.rs)"] --> INGEST["Ingest Flow"]
    CLI --> STANDALONE["Standalone Query Flow"]
    CLI --> DIST["Distributed Flow (feature=distributed)"]

    INGEST --> STORAGE["storage.rs (Lance read/write)"]
    STANDALONE --> QUERY["query.rs (DataFusion/Lance query)"]
    QUERY --> STORAGE

    DIST --> CLUSTER["cluster.rs (Scheduler/Executor bootstrap)"]
    DIST --> DQUERY["query.rs distributed client"]
    DQUERY --> DSERDE["distributed_serde.rs (logical serde)"]
    CLUSTER --> DSERDE
    CLUSTER --> PSERDE["cluster.rs composed physical serde"]

    STORAGE --> LANCE["Lance"]
    QUERY --> DF["DataFusion"]
    CLUSTER --> BALLISTA["Ballista"]
```

## 2. Module Responsibilities

| Module | Role | Notes |
|---|---|---|
| `main.rs` | CLI dispatch and mode orchestration | keep heavy business logic out of the CLI layer |
| `lib.rs` | Public API surface and demo data generator | exports module namespace and helper functions |
| `storage.rs` | Lance IO boundary | dataset open/write and DataFusion table provider conversion |
| `query.rs` | Query execution facade | local SQL, vector search, remote distributed SQL client |
| `cluster.rs` | Distributed runtime bootstrap | scheduler/executor startup, table registration, physical plan serde |
| `distributed_serde.rs` | Logical and table-provider serde bridge | keeps Lance table provider transport working across Ballista |
| `crates/framework/tests/integration_test.rs` | End-to-end smoke tests | covers standalone and distributed scenarios |

## 3. CLI to Call-Path Mapping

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

## 4. Key Runtime Sequences

### 4.1 Standalone Query Sequence

```mermaid
sequenceDiagram
    participant U as User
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

### 4.2 Distributed Query Sequence

```mermaid
sequenceDiagram
    participant U as User
    participant CLI as main.rs
    participant C as cluster.rs
    participant B as Ballista
    participant Q as query.rs
    participant LSer as distributed_serde.rs

    U->>CLI: scheduler --bind ...
    CLI->>C: start_scheduler(...)
    C->>B: start_server with logical and physical serde overrides

    U->>CLI: executor --scheduler --bind --data-path
    CLI->>C: start_executor(...)
    C->>B: start_executor_process(...)

    U->>CLI: distributed-query --scheduler --sql
    CLI->>Q: distributed_sql_script(...)
    Q->>B: SessionContext::remote_with_state(...)
    Q->>LSer: use lance_ballista_logical_serde()
    B-->>Q: RecordBatches
    Q-->>CLI: result batches
```

## 5. `cluster.rs` vs `distributed_serde.rs`

- `distributed_serde.rs` handles logical and table-provider layer serialization for Lance provider transport
- `cluster.rs` handles physical extension plan serialization and runtime startup for scheduler and executor
- practical split:
  - `distributed_serde.rs`: logical side
  - `cluster.rs`: physical side plus process wiring

## 6. Data and Temp Directory Behavior

- user `--data-path` directories persist until manually removed
- executor work dir is auto-created if missing
- test temp directories are ephemeral and auto-cleaned by `tempfile`

## 7. Extension Points

### 7.1 Add a New CLI Mode

1. Add a variant in `Mode` enum in `main.rs`.
2. Add a matching branch in `main()`.
3. Delegate real logic to a target module.

### 7.2 Add a New Distributed Serde Object

1. Implement it in `distributed_serde.rs` for logical scope or `cluster.rs` for physical scope.
2. Compose with Ballista fallback codec instead of replacing it wholesale.
3. Extend distributed smoke coverage in `crates/framework/tests/integration_test.rs`.

### 7.3 Extend Demo Data Fields

1. Update `lib.rs::demo_schema`.
2. Update `lib.rs::build_test_batches`.
3. Re-validate ingest plus standalone query flow.

## 8. Developer Checklist Before Commit

- `cargo fmt`
- `cargo check -p gaussinfra-framework`
- if touching distributed code:
  - `cargo check -p gaussinfra-framework --features distributed`
- run relevant `smoke_*` integration tests

## 9. Documentation Responsibilities

- root `README.md`: public GitHub landing page
- `docs/en/README.md`: English navigation root
- `docs/en/SYSTEM_DESIGN.md`: architecture and roadmap context
- `docs/en/DEVELOPER_GUIDE.md`: module and workflow understanding
- `docs/en/QUICK_START.md`: runnable commands and troubleshooting
- `docs/en/AGENT_PLAYBOOK.md`: agent-specific working rules
