<p align="center">
  <img src="https://img.shields.io/badge/language-Rust-f74c00" alt="Rust">
  <img src="https://img.shields.io/badge/workspace-Cargo-0b7285" alt="Cargo">
  <img src="https://img.shields.io/badge/storage-Lance-2563eb" alt="Lance">
  <img src="https://img.shields.io/badge/query-DataFusion-7c3aed" alt="DataFusion">
  <img src="https://img.shields.io/badge/distributed-Ballista-0f766e" alt="Ballista">
  <img src="https://img.shields.io/badge/status-prototype-dd6b20" alt="Prototype">
</p>

<h1 align="center">GaussInfra</h1>

<p align="center">
  Source-level distributed analytics integration for Lance tables with DataFusion and Ballista.
</p>

<p align="center">
  <a href="docs/en/README.md">English</a>
  |
  <a href="docs/zh-CN/README.md">Simplified Chinese</a>
</p>

<p align="center">
  <a href="docs/en/QUICK_START.md">Quick Start</a>
  |
  <a href="docs/en/SYSTEM_DESIGN.md">System Design</a>
  |
  <a href="docs/en/DEVELOPER_GUIDE.md">Developer Guide</a>
  |
  <a href="docs/en/AGENT_PLAYBOOK.md">Agent Playbook</a>
</p>

---

## Overview

GaussInfra keeps the integration surface explicit across:

- Lance for dataset storage and vector indexing
- DataFusion for local query planning and execution
- Ballista for distributed scheduling and execution

The repository is intentionally narrow:

- keep storage, query, and cluster responsibilities separate
- validate standalone and distributed paths in one workspace
- document the implementation in a language-first docs tree

## Current Capability Snapshot

- ingest demo batches into a Lance dataset
- run standalone SQL against a registered Lance table
- run standalone vector search on the `embedding` column
- start Ballista scheduler and executor with `distributed` feature enabled
- submit distributed SQL, including multi-statement prepare plus query flow
- verify standalone and distributed smoke paths in integration tests

## Architecture Snapshot

```text
                    +--------------------+
                    |    GaussInfra CLI  |
                    |  crates/framework  |
                    +---------+----------+
                              |
         +--------------------+--------------------+
         |                    |                    |
         v                    v                    v
 +---------------+    +---------------+    +---------------+
 |  storage.rs   |    |   query.rs    |    |  cluster.rs   |
 | Lance IO      |    | SQL / vector  |    | Scheduler /   |
 | table bridge  |    | query facade  |    | executor boot |
 +-------+-------+    +-------+-------+    +-------+-------+
         |                    |                    |
         v                    v                    v
     +-------+           +-----------+        +-----------+
     | Lance |           |DataFusion |        | Ballista  |
     +-------+           +-----------+        +-----------+
```

## Documentation Layout

| Language | Entry | Pages |
|---|---|---|
| English | [`docs/en/README.md`](docs/en/README.md) | README, System Design, Developer Guide, Quick Start, Agent Playbook |
| Simplified Chinese | [`docs/zh-CN/README.md`](docs/zh-CN/README.md) | README, System Design, Developer Guide, Quick Start |

## Start Here

| Goal | Recommended Page |
|---|---|
| Understand architecture and scope | [`docs/en/SYSTEM_DESIGN.md`](docs/en/SYSTEM_DESIGN.md) |
| Understand module boundaries and call paths | [`docs/en/DEVELOPER_GUIDE.md`](docs/en/DEVELOPER_GUIDE.md) |
| Build, run, and test quickly | [`docs/en/QUICK_START.md`](docs/en/QUICK_START.md) |
| Work with AI-agent incremental changes | [`docs/en/AGENT_PLAYBOOK.md`](docs/en/AGENT_PLAYBOOK.md) |
| Read the Chinese docs tree | [`docs/zh-CN/README.md`](docs/zh-CN/README.md) |

## Repository Layout

- `crates/framework/`: integration crate (`storage`, `query`, `cluster`, `distributed_serde`, `main`)
- `deps/`: upstream submodules (`lance`, `datafusion`, `ballista`)
- `docs/`: language-first documentation roots
- `scripts/`: local helper scripts such as `prepare_protoc.sh`
- `data/`: local datasets and executor work directories
- `tests/` and `crates/framework/tests/`: integration smoke test scope

## Minimal Commands

```bash
eval "$(./scripts/prepare_protoc.sh --print-env)"

cargo fmt
cargo check -p gaussinfra-framework
cargo check -p gaussinfra-framework --features distributed

cargo test -p gaussinfra-framework
cargo test -p gaussinfra-framework --features distributed
```
