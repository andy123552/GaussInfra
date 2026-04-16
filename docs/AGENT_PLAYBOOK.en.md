# AGENT_PLAYBOOK (EN)

This document is for AI-agent incremental modifications on `GaussInfraMVP`.

## 1. Scope

- Workspace root: `/home/zjh/Projects/GaussInfraMVP`
- Primary crate: `crates/framework`
- Key upstream dependencies (git submodules): `deps/lance`, `deps/ballista`
- Supported modes:
  - Standalone (DataFusion + Lance)
  - Distributed (Ballista scheduler/executor/client), behind Cargo feature `distributed`

## 2. Code Map (Do Not Guess)

| File | Responsibility | Key Entrypoints |
|---|---|---|
| `crates/framework/src/main.rs` | CLI command routing | `Mode::*` match in `main()` |
| `crates/framework/src/lib.rs` | Public module exports + demo data generator | `build_test_batches`, `random_query_vector` |
| `crates/framework/src/storage.rs` | Lance dataset read/write and table provider binding | `write_batches`, `open_dataset`, `table_provider` |
| `crates/framework/src/query.rs` | SQL + vector query execution, distributed client flow | `sql_query`, `vector_search`, `distributed_sql_script` |
| `crates/framework/src/cluster.rs` | Ballista scheduler/executor bootstrap and registration | `start_scheduler`, `start_executor` |
| `crates/framework/src/distributed_serde.rs` | Logical plan/table-provider serializer-deserializer bridge between DataFusion and Ballista | `LanceLogicalPlanSerde`, `lance_ballista_logical_serde` |
| `crates/framework/tests/integration_test.rs` | Smoke tests (standalone + distributed) | `smoke_*` tests |

## 3. Runtime and Data Path Rules

- `--data-path` is explicit user input.
- Executor startup auto-creates work directory (`create_dir_all`).
- User-provided data directories are not auto-cleaned.
- Integration tests use `tempfile::tempdir()` and auto-clean on drop.

## 4. Non-Negotiable Invariants

- Keep CLI behavior backward-compatible unless explicitly requested.
- Keep `distributed` as opt-in feature gate; do not move Ballista into default build path.
- Preserve Lance table-provider serialization compatibility:
  - Keep the table-provider magic marker stable unless versioning plan is added.
- Any new distributed physical extension must compose with Ballista codec, not replace it.
- Do not silently change `data_path` ownership/cleanup semantics.

## 5. Incremental Change Protocol

1. Locate smallest write scope (single module first).
2. Map call chain from `main.rs` to target module before editing.
3. Apply minimal patch.
4. Run formatting + compile checks:
   - `cargo fmt`
   - `cargo check -p gaussinfra-framework`
   - If touching distributed flow: `cargo check -p gaussinfra-framework --features distributed`
5. Run targeted tests:
   - `cargo test -p gaussinfra-framework smoke_ingest_and_query`
   - If distributed path changed: distributed smoke tests.
6. Report:
   - Changed files
   - Behavior change
   - Validation commands and results
   - Residual risks

## 6. Debugging Protocol

Follow this order to avoid blind patching.

1. Classify failure domain:
   - CLI parse/dispatch (`main.rs`)
   - Local query execution (`query.rs`, `storage.rs`)
   - Distributed startup (`cluster.rs`)
   - Plan serialization (`distributed_serde.rs`, `cluster.rs`)
2. Reproduce with smallest command.
3. Confirm feature gate:
   - If distributed command fails, check build included `--features distributed`.
4. Verify external table registration assumptions:
   - `CREATE EXTERNAL TABLE ... STORED AS LANCE LOCATION ...`
5. If distributed query fails on decode/encode:
   - Inspect logical serializer-deserializer (`distributed_serde.rs`)
   - Inspect physical serializer-deserializer composition (`cluster.rs`)
6. Only then patch.

## 7. Fast Task-to-File Mapping

| Task | Edit First |
|---|---|
| Add new CLI mode | `main.rs` |
| Add new standalone query helper | `query.rs` |
| Change dataset read/write behavior | `storage.rs` |
| Tune scheduler/executor startup | `cluster.rs` |
| Support new extension plan serde | `distributed_serde.rs` and/or `cluster.rs` |
| Change test orchestration | `crates/framework/tests/integration_test.rs` |

## 8. Validation Matrix

| Change Type | Minimum Validation |
|---|---|
| Docs only | Markdown lint/readability check |
| Standalone flow | `cargo check`, standalone smoke test |
| Distributed flow | `cargo check --features distributed`, distributed smoke tests |
| Serialization behavior | distributed Lance-table query smoke test |

## 9. Definition of Done (Agent)

- Behavior change is explicit and documented.
- No unrelated code churn.
- Compilation checks pass for affected feature set.
- Relevant smoke test path passes.
- Report includes rollback hint if change is risky.
