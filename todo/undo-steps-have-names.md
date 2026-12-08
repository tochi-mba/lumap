---
id: undo-steps-have-names
title: Undo steps have names, shown on Undo/Redo hover
status: open
priority: 2
area: ui
files: [crates/lumap-core/src/undo.rs]
depends: []
added: 2026-12-08
---
Plan docs/plans/lab-ui-parity.md PR 1: History keeps a label per step (push_named / name_top, undo_label, redo_label); a coalesced run keeps its first name. Done: core unit tests, 'Undo: ...' on hover.
