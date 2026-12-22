---
id: docs-developer-reference-stage-json
title: The game kit reference: every field of stage.json, with type, meaning and an example
status: open
priority: 3
area: docs
files: [docs/developers/game-kit.md, docs/developers/unity.md, crates/lumap-core/src/game/mod.rs]
depends: [docs-snippets-are-checked-in-ci]
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

`docs/developers/game-kit.md` names the parts of `stage.json` version 2; it does not give every field with its type and an example. Add:
1. A table of every field: type, unit, when it is left out, example. A test compares the table with what the exporter writes, so a new field without a row fails.
2. One table of the surface roles (it is on `unity.md` today), linked from both.
3. The messages a game gets and sends, linked to `docs/reference/osc.md` and not repeated. One name for them: the game pages say "Vision OSC", `osc.md` says "What lumap sends to a game".
4. Other engines (the Godot starter), the checklist for a game on the same computer, and what only the real rig shows.
5. The helpers: `unity_adaptive_stage_helper()` and `godot_adaptive_stage_helper()` in `crates/lumap-core/src/game/fixtures.rs` are text that no exported file holds. Either the kit writes them (a code change: a to-do of its own) or the page keeps saying so.

## Docs & ADRs to update

- User documentation pages: `docs/developers/game-kit.md`, `docs/developers/unity.md`.
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
