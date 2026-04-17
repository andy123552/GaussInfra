# GaussInfra

Distributed analytics integration for Lance tables with DataFusion and Ballista.

Quick Start | System Design | Developer Guide | Agent Playbook

[Quickstart (EN)](docs/QUICKSTART.en.md) | [System Design (EN)](docs/SYSTEM_DESIGN.en.md) | [Developer Guide (EN)](docs/DEVELOPER_GUIDE.en.md) | [Agent Playbook (EN)](docs/AGENT_PLAYBOOK.en.md)  
[Quickstart (ZH)](docs/QUICKSTART.zh-CN.md) | [System Design (ZH)](docs/SYSTEM_DESIGN.zh-CN.md) | [Developer Guide (ZH)](docs/DEVELOPER_GUIDE.zh-CN.md) | [Docs Index (ZH)](docs/README.zh-CN.md)

* * *

## What Is GaussInfra?

GaussInfra provides a source-level integration skeleton across:

- Lance for storage and vector indexing
- DataFusion for local SQL execution
- Ballista for distributed scheduling and execution

The repository focuses on MVP integration quality, clear module boundaries, and reliable incremental evolution.

* * *

## Repository Navigation

| Goal | Start Here |
|---|---|
| Understand roadmap, goals, and TODOs | [`docs/SYSTEM_DESIGN.en.md`](docs/SYSTEM_DESIGN.en.md) |
| Understand code architecture and call paths | [`docs/DEVELOPER_GUIDE.en.md`](docs/DEVELOPER_GUIDE.en.md) |
| Build, run, and test quickly | [`docs/QUICKSTART.en.md`](docs/QUICKSTART.en.md) |
| Run AI-agent incremental changes safely | [`docs/AGENT_PLAYBOOK.en.md`](docs/AGENT_PLAYBOOK.en.md) |
| Read Chinese docs | [`docs/README.zh-CN.md`](docs/README.zh-CN.md) |

* * *

## Repository Layout

- `crates/framework/`: integration crate (`storage`, `query`, `cluster`, `distributed_serde`)
- `deps/`: upstream submodules (`lance`, `datafusion`, `ballista`)
- `docs/`: design, developer, quickstart, and agent playbook documents
- `tests/` and `crates/framework/tests/`: integration smoke test scopes

* * *

## Minimal Run Commands

For full procedures and troubleshooting, use Quickstart docs.

```bash
# build checks
cargo check -p gaussinfra-framework
cargo check -p gaussinfra-framework --features distributed

# tests
cargo test -p gaussinfra-framework
cargo test -p gaussinfra-framework --features distributed
```
