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

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
