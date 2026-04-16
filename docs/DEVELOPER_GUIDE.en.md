# DEVELOPER_GUIDE (EN)

This guide is code-first. It focuses on architecture, call relationships, and extension points.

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
| `main.rs` | CLI dispatch and mode orchestration | No heavy business logic; delegates to module APIs |
| `lib.rs` | Public API surface and demo batch generator | Also exports module namespace |
| `storage.rs` | Lance IO boundary | Dataset open/write + DataFusion table provider conversion |
| `query.rs` | Query execution facade | Local SQL, vector search, remote distributed SQL client |
| `cluster.rs` | Distributed runtime bootstrap | Scheduler/executor startup, table registration, physical plan serde |
| `distributed_serde.rs` | Logical/table-provider serializer-deserializer bridge | Ensures Lance table provider works across Ballista transport |
| `tests/integration_test.rs` | End-to-end smoke tests | Covers standalone and distributed scenarios |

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

### 4.1 Standalone query sequence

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

### 4.2 Distributed query sequence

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
    C->>B: start_server with logical+physical serde overrides

    U->>CLI: executor --scheduler --bind --data-path
    CLI->>C: start_executor(...)
    C->>B: start_executor_process(...)

    U->>CLI: distributed-query --scheduler --sql
    CLI->>Q: distributed_sql_script(...)
    Q->>B: SessionContext::remote_with_state(...)
    Q->>LSer: use lance_ballista_logical_serde()
    B-->>Q: RecordBatches
    Q-->>CLI: Result batches
```

## 5. `cluster.rs` vs `distributed_serde.rs`

- `distributed_serde.rs` handles logical/table-provider layer serialization for Lance table provider transport.
- `cluster.rs` handles physical extension plan serialization (`FilteredReadExec`) and runtime startup for scheduler/executor.
- They are related by scope:
  - `distributed_serde.rs` = logical side
  - `cluster.rs` = physical side + process wiring

## 6. Data and Temp Directory Behavior

- User `--data-path` directories persist until manually removed.
- Executor work dir is auto-created if missing.
- Test temp directories are ephemeral and auto-cleaned by `tempfile`.

## 7. Extension Points

### 7.1 Add a new CLI mode

1. Add variant in `Mode` enum (`main.rs`).
2. Add match branch in `main()`.
3. Delegate logic to target module (avoid packing logic into `main.rs`).

### 7.2 Add a new distributed serde object

1. Define serializer-deserializer in `distributed_serde.rs` (logical) or `cluster.rs` (physical).
2. Compose with fallback Ballista codec (do not hard replace globally).
3. Add/extend distributed smoke test in `integration_test.rs`.

### 7.3 Add new data generation fields

1. Update schema in `lib.rs::demo_schema`.
2. Update batch builder in `lib.rs::build_test_batches`.
3. Validate ingest + standalone query smoke path.

## 8. Developer Checklist Before Commit

- `cargo fmt`
- `cargo check -p gaussinfra-framework`
- If touching distributed code:
  - `cargo check -p gaussinfra-framework --features distributed`
- Run relevant `smoke_*` integration tests.
