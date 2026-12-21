---
id: widget-loader-survives-a-hung-drive
title: A hung mapped drive does not stall every widget's file loader
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/widget/files.rs]
depends: []
added: 2026-12-21
---
Widgets open only regular files now, but a regular file on a mapped drive that hangs still blocks the one loader thread (never a frame), so every photo and text widget stops updating. Also a second window's plain Save still deletes an autosave another window wrote for the same file.

## Docs & ADRs to update
docs/design/widgets.md
