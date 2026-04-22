# GaussInfra Documentation

English documentation root for GaussInfra.

This tree is organized by language first, then by reader task:

- understand the target architecture
- understand the current code layout
- get the environment running quickly
- make agent-driven changes safely

## Documents

| Page | Purpose |
|---|---|
| [`README.md`](README.md) | English docs index and reading order |
| [`SYSTEM_DESIGN.md`](SYSTEM_DESIGN.md) | Architecture, goals, module boundaries, roadmap |
| [`DEVELOPER_GUIDE.md`](DEVELOPER_GUIDE.md) | Code map, call paths, extension points, developer checklist |
| [`QUICK_START.md`](QUICK_START.md) | Setup, runnable commands, tests, troubleshooting |
| [`AGENT_PLAYBOOK.md`](AGENT_PLAYBOOK.md) | AI-agent change protocol and invariants |

## Suggested Reading Order

1. Start with [`SYSTEM_DESIGN.md`](SYSTEM_DESIGN.md) for architecture context.
2. Read [`DEVELOPER_GUIDE.md`](DEVELOPER_GUIDE.md) before changing code.
3. Use [`QUICK_START.md`](QUICK_START.md) for setup and verification commands.
4. Use [`AGENT_PLAYBOOK.md`](AGENT_PLAYBOOK.md) when work is driven by an agent.

## Current Implementation Snapshot

- run commands from the repository root, for example after `cd <repo-root>`
- primary crate at `crates/framework`
- standalone path built on Lance plus DataFusion
- distributed path built on Ballista behind Cargo feature `distributed`
- integration smoke tests in `crates/framework/tests/integration_test.rs`

## Language Navigation

- English root: [`README.md`](README.md)
- Chinese root: [`../zh-CN/README.md`](../zh-CN/README.md)
