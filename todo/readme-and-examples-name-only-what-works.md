---
id: readme-and-examples-name-only-what-works
title: README and the examples send developers to the right page, and every line is true
status: open
priority: 3
area: docs
files: [README.md, examples/unity-starter/README.md, examples/godot-starter, examples/touchdesigner-starter, examples/atelier-room-game.lumap.toml]
depends: [docs-dead-labels-and-the-list-that-excuses-them]
added: 2026-12-22
---
Split from `docs-developers-area` on 2026-12-22.

Not looked at in the first part, which kept to `docs/developers/`.

1. `README.md`: the developer parts (the game kit, the companion, OSC, the lab) shrink to one paragraph and a link to Build on lumap. Its dead labels are `docs-dead-labels-and-the-list-that-excuses-them`'s: do that first.
2. `examples/unity-starter/README.md`, the Godot one and the TouchDesigner one: each step, menu name, address and class against the code, as was done for the pages. `docs/developers/unity.md` now says that a surface's role comes from a word anywhere in its name (`crates/lumap-core/src/game/mod.rs`); the examples say the same.
3. `examples/*.lumap.toml` pass `lumap validate`, and each comment in them is true.

Done looks like: a list of each claim changed, with the file and line that proves the new one.

## Docs & ADRs to update

- User documentation pages: none under `docs/`, unless an example turns out to disagree with its page.
- UI copy, glossary & validation: `docs/terms.json` when a word needs explaining, then `cargo xtask docs`, `check-site-docs` and `check-docs`. Never add a line to `docs/ordinary-names.txt` to excuse a label.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: one line in `CHANGELOG.md` under Unreleased; `docs/reference/whats-new/0-16.md` only if a user sees it.
