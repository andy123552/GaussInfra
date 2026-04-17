---
name: prompt-log
description: Manage Prompt_log/ entries in this repo — add new log entries (spec/review/decision/task/debug/doc/refactor/note), update the index and 当前状态 pointers, enforce registry.toml enumerations and the append-only rule. Trigger when the user asks to "记录一条 log"、"归档这次 review"、"新开 decision"、"log 一个 task"、"加到 prompt log"、adds an entry to Prompt_log/, resolves an open checkbox, or lands code that corresponds to a log's P-item. Do NOT trigger for ordinary code edits or for docs under docs/.
---

# Prompt Log Skill

Project-specific skill that enforces the `Prompt_log/` workflow.

## Files (do not guess)

All paths are relative to the repository root.

- `Prompt_log/README.md` — dynamic index + 当前状态 (Log HEAD / Code baseline / 未决事项)
- `Prompt_log/registry.toml` — allowed `type` and `provider` enumerations; source of truth
- `Prompt_log/NNNN-type-byProvider-slug.md` — append-only log entries

## Core invariants (non-negotiable)

1. **Append-only**: never modify the body or frontmatter of an existing log entry except for legal `status` transitions (`open → resolved | superseded`).
2. **Registry-gated**: `type` and `provider` must exist in `registry.toml`. If missing, stop and instruct the user to extend the registry in a separate commit first.
3. **Sequential IDs**: `NNNN` is the previous max + 1, 4-digit zero-padded.
4. **README is the only writable meta-file**: it may be updated to reflect new entries, status changes, and pointer moves. Log entries themselves are frozen.
5. **One interaction = one entry**: do not bundle multiple unrelated topics into a single log file.

## Protocol A — create a new log entry

1. Read `Prompt_log/registry.toml`. Confirm target `type` and `provider` are listed.
   - If not listed: stop. Tell the user to add the missing key to `registry.toml` in a separate commit (`log-registry: add type xxx`) before creating the entry.
2. List `Prompt_log/` and find the highest existing `NNNN`. New id = max + 1.
3. Compose filename `NNNN-type-byProvider-slug.md`:
   - `type` ∈ keys of `[types]` in registry
   - `provider` ∈ keys of `[providers]` in registry
   - `slug`: English, lowercase, hyphen-case, ≤ 6 words
4. Write the file with this frontmatter (exact field order):
   ```yaml
   ---
   id: NNNN
   type: <type>
   provider: <provider>
   date: <YYYY-MM-DD, today>
   status: open | resolved     # new spec is usually resolved; review/decision/task start as open
   supersedes: []
   related: [<related_ids>]
   ---
   ```
5. Body sections (Chinese prose, English technical terms retained):
   - `## 上下文` — what triggered this entry, what input it's based on
   - `## 主体` — the actual content (spec / review findings / decision rationale / task prompt + result / debug notes)
   - `## 结论与后续` — outcome; if there are follow-up items, use `- [ ]` checkboxes with P0/P1 labels
   - `## 引用` — code paths (with line numbers if precise), docs, configs
6. Update `Prompt_log/README.md`:
   - Append a row to the index table
   - Update **当前状态 → Log HEAD** to the new id
   - Update **当前状态 → 未决事项** to reflect new open items (or remove if resolved)
   - Leave **Code baseline** unchanged unless this entry itself represents landed code
7. Propose a single commit covering both the new file and README update:
   ```
   log: NNNN-type-byProvider-slug
   ```

## Protocol B — resolve open items / advance Code baseline

When code lands that addresses a checkbox in a prior log entry:

1. For significant changes, suggest commit message with log reference:
   ```
   <conventional type>(scope): <what>

   Ref: NNNN [Pn-m]
   ```
2. After merge, update `Prompt_log/README.md`:
   - Move **Code baseline** forward if the landed work was driven by a `task`-type entry (or by the most recent actionable entry)
   - Update **未决事项** to reflect remaining open checkboxes
3. If ALL checkboxes of an entry are complete:
   - Change that entry's frontmatter `status` from `open` to `resolved` (this is the one allowed log-file edit)
   - Update the status column in README's index table
4. Small changes (typos, local formatting, comments) do NOT require `Ref:` and do NOT advance Code baseline.

## Protocol C — supersede a prior entry

When a prior entry's conclusion needs revision:

1. Do NOT edit the old entry's body.
2. Create a new entry with:
   - `type` reflecting the new work (usually `decision` or `review`)
   - `supersedes: [<old_id>]` in frontmatter
3. Change the old entry's frontmatter `status` to `superseded`. Update README's index status column.

## Deciding `type` and `provider`

| Situation | `type` |
|---|---|
| Initial plan / requirement / agent input | `spec` |
| Code or doc audit, findings, recommendations | `review` |
| A yes/no or A/B choice needing a record (ADR-style) | `decision` |
| Agent dispatched to do a bounded unit of work | `task` |
| Debugging session notes | `debug` |
| Doc-only update that's worth narrating | `doc` |
| Restructure of code or architecture | `refactor` |
| Meeting minutes, discussion summary | `note` |

| Originator | `provider` |
|---|---|
| User's prompt / hand-authored input | `byJiahao` |
| Claude's analysis, review, proposal | `byClaude` |
| A subagent's produced artifact | `byAgent` |
| Consensus from discussion between user + Claude | `byMixed` |

## Validation checklist (run before proposing the commit)

- [ ] Filename matches `NNNN-type-byProvider-slug.md` exactly
- [ ] `type` present in `registry.toml [types]`
- [ ] `provider` present in `registry.toml [providers]`
- [ ] `NNNN` = previous max + 1 (no gaps, no duplicates)
- [ ] Frontmatter has all 7 fields in order
- [ ] `date` is today, format `YYYY-MM-DD`
- [ ] README index row added in the right place (chronological)
- [ ] README 当前状态 Log HEAD updated
- [ ] README 当前状态 未决事项 reflects actual open items
- [ ] Body includes 上下文 / 主体 / 结论与后续 / 引用 sections

## What this skill does NOT do

- Does not edit source code under `crates/`, `deps/`, or documents under `docs/`
- Does not invent new `type` or `provider` values — extending the registry is a separate user-driven step
- Does not retroactively rewrite log entries (append-only)
- Does not require a log entry for trivial changes; only significant decisions, reviews, tasks, and specs are worth logging

## Example invocation

**User**: 帮我把刚才对 P0-2 的修复方案记一条 log。

**Claude** (this skill):

1. Reads `Prompt_log/registry.toml` — confirms `task` and `byClaude` are valid
2. Lists `Prompt_log/` — finds max id is `0002`; new id = `0003`
3. Drafts `0003-task-byClaude-dedupe-lance-factory.md` with frontmatter `type: task, provider: byClaude, status: open`
4. Body: 上下文 (引用 0002 P0-2) / 主体 (修改计划) / 结论与后续 (checkbox) / 引用 (cluster.rs:85, query.rs:48)
5. Updates README: index + Log HEAD → 0003 + 未决事项
6. Proposes commit: `log: 0003-task-byClaude-dedupe-lance-factory`
