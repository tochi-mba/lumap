---
id: code-studio-feature-goes
title: The `studio` feature that switches nothing is gone
status: open
priority: 3
area: vision
files: [crates/lumap-vision/Cargo.toml]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `crates/lumap-vision/Cargo.toml` has `studio = []`. No `cfg` in the code names it.

**What a person meets.** Nothing. A developer may think it turns something on.

**Done looks like.** The feature is gone, and so is any mention in workflows, xtask or the docs (grep for it). `cargo xtask ci` passes.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- None expected.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-aa8299b62e3868e5b): Written 2026-12-22, not built or run: see docs/plans/untested/code-studio-feature-goes.md
