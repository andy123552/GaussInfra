# Agent Playbook

This document is for AI-agent incremental modifications on `GaussInfra`.

## 1. Scope

- run commands from the repository root, for example after `cd <repo-root>`
- primary crate: `crates/framework`
- key upstream dependencies: `deps/lance`, `deps/datafusion`, `deps/ballista`
- supported modes:
  - standalone
  - distributed behind Cargo feature `distributed`

## 2. Code Map

| File | Responsibility | Key Entrypoints |
|---|---|---|
| `crates/framework/src/main.rs` | CLI command routing | `Mode::*` in `main()` |
| `crates/framework/src/lib.rs` | Public exports and demo data generator | `build_test_batches`, `random_query_vector` |
| `crates/framework/src/storage.rs` | Lance dataset read/write and table provider binding | `write_batches`, `open_dataset`, `table_provider` |
| `crates/framework/src/query.rs` | SQL, vector query, distributed client flow | `sql_query`, `vector_search`, `distributed_sql_script` |
| `crates/framework/src/cluster.rs` | Ballista scheduler/executor bootstrap | `start_scheduler`, `start_executor` |
| `crates/framework/src/distributed_runtime.rs` | Shared distributed session/runtime helpers | `build_distributed_session_state`, `block_on_lance` |
| `crates/framework/src/distributed_serde.rs` | Logical plan and table-provider serde bridge | `LanceLogicalPlanSerde`, `lance_ballista_logical_serde` |
| `crates/framework/tests/integration_test.rs` | Smoke tests | `smoke_*` tests |

## 3. Runtime and Data Path Rules

- `--data-path` is explicit user input
- executor startup auto-creates work directory
- user-provided data directories are not auto-cleaned
- integration tests use `tempfile::tempdir()` and clean on drop

## 4. Non-Negotiable Invariants

- keep CLI behavior backward-compatible unless explicitly requested
- keep `distributed` as an opt-in feature gate
- preserve Lance table-provider serialization compatibility
- compose with Ballista codec instead of replacing it outright
- do not silently change `data_path` ownership or cleanup semantics

## 5. Incremental Change Protocol

1. Locate the smallest write scope.
2. Map the call chain from `main.rs` to the target module before editing.
3. Apply the minimal patch.
4. Run:
   - `cargo fmt`
   - `cargo check -p gaussinfra-framework`
   - `cargo check -p gaussinfra-framework --features distributed` when distributed flow is touched
5. Run targeted smoke tests.
6. Report:
   - changed files
   - behavior change
   - validation commands and results
   - residual risks

## 6. Debugging Protocol

1. Classify the failure domain:
   - CLI parse or dispatch
   - local query execution
   - distributed startup
   - plan serialization
2. Reproduce with the smallest command.
3. Confirm the feature gate when distributed flow is involved.
4. Verify external table registration assumptions.
5. Inspect logical serde first, then physical serde.
6. Only then patch.

## 7. Fast Task-to-File Mapping

| Task | Edit First |
|---|---|
| Add new CLI mode | `main.rs` |
| Add new standalone query helper | `query.rs` |
| Change dataset read/write behavior | `storage.rs` |
| Tune scheduler/executor startup | `cluster.rs` |
| Support new extension plan serde | `distributed_serde.rs` or `cluster.rs` |
| Change test orchestration | `crates/framework/tests/integration_test.rs` |

## 8. Validation Matrix

| Change Type | Minimum Validation |
|---|---|
| Docs only | readability and link check |
| Standalone flow | `cargo check`, standalone smoke test |
| Distributed flow | `cargo check --features distributed`, distributed smoke tests |
| Serialization behavior | distributed Lance-table smoke test |

## 9. Definition of Done

- behavior change is explicit
- no unrelated churn
- affected feature set compiles
- relevant smoke path passes
- report includes rollback hint if the change is risky
