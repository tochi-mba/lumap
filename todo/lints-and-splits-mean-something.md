---
id: lints-and-splits-mean-something
title: Cast lints check something, and files are split by concern not by batch
status: open
priority: 3
area: xtask
files: [Cargo.toml]
depends: []
added: 2026-12-20
---
Wiring review 2026-12-20 (153 claims sampled, 17 not true as written; 356 public items with no production caller). 1,293 allow attributes, 627 in production (too_many_lines 123, too_many_arguments 85, dead_code 18). The four cast lints are off workspace-wide (Cargo.toml 103), so 237 per-item cast allows are noise and no cast is checked. Files split by delivery batch to pass the 1000-line gate: control_room_ext.rs, control_batch7.rs, batch6_routes.rs, batch7_routes.rs, batch7_sync.rs; 51 files are at 950 lines or more. 22 features live under string keys in Project::extra, outside validate and migrate. The 0.16 What's new page describes unreleased work (docs/reference/whats-new/0-16.md 54-93) while the version is still 0.16.0 and 319 to-do files tell tasks to write there: the owner decides the version. To-do lag: scan-again-and-keep-everything, aim-a-camera-by-the-wall and crate-licences-ship-with-lumap look built: audit and close with evidence.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**No UI:** nothing a person sees changes. It is about whether the checks the project runs still check anything.

**This file is eight tasks.** Each needs its own change; two need the owner.

**Checked:** the four cast lints are set to "allow" for the whole workspace in Cargo.toml (lines 103 to 106: `cast_precision_loss`, `cast_possible_truncation`, `cast_sign_loss`, `cast_possible_wrap`). `scan-again-and-keep-everything` is no longer on the list; `aim-a-camera-by-the-wall` and `crate-licences-ship-with-lumap` still are.

**Split when taken:**
1. Cast lints: either turn them on and fix or allow each cast with a reason, or delete the 237 per-item allows that do nothing. Pick one; say which in the commit. Done: `cargo clippy` in `xtask ci` checks casts, or no dead allow is left.
2. `too_many_lines` (123) and `too_many_arguments` (85) allows: a count in `xtask ci` that may only go down (a ratchet), so new ones need a reason. Done: the ratchet fails on a new allow.
3. Files split by batch (control_room_ext.rs, control_batch7.rs, batch6_routes.rs, batch7_routes.rs, batch7_sync.rs): rename and regroup by what they do. No behaviour change; tests untouched. Done: no file is named after a batch.
4. The 51 files at 950 lines or more: list them in the pull request and split the five worst by concern.
5. The 22 features kept under string keys in `Project::extra`: an ADR that says which become real fields with validate and migrate, and in what order. Each move is then its own task (a schema change).
6. **Was the owner's decision:** the What's new page for 0.16 (docs/reference/whats-new/0-16.md) describes work that is not released while the version is still 0.16.0, and hundreds of to-do files tell tasks to write there. Decided (D5): the next version is 0.17.0, notes go in docs/reference/whats-new/0-17.md (the to-dos' footers now name it), and the unreleased work moves off the 0.16 page (docs-dead-labels-and-the-list-that-excuses-them does the move).
7. To-dos that look built: audit `aim-a-camera-by-the-wall` and `crate-licences-ship-with-lumap` against the code and close each with evidence, or say what is left. (todo/hear-anything-the-computer-plays.md is another: see the note in it.)
8. The 356 public items with no production caller: list them; delete what is dead, and for the rest say which task wires them (CONTRIBUTING.md, "Wire it, or do not claim it").

**Done looks like:** this file is replaced by those tasks (`todo.py add` each, `done` this one in the same change), as the list's rule 6 asks.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D5 decided: 0.17.0 and whats-new/0-17.md; item 6 no longer asks. The footers of the to-dos were changed to 0-17.md on 2026-12-22.
