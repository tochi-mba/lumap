---
id: second-windows-save-keeps-the-others-autosave
title: A second window's Save keeps the autosave another window wrote
status: open
priority: 3
area: session
files: [crates/lumap-session/src/autosave.rs]
depends: []
added: 2026-12-21
---
Split from widget-loader-survives-a-hung-drive: with the same show open in two windows, a plain Save in one deletes the autosave the other wrote for that file, so the other window's unsaved work has no recovery copy. Verify in autosave.rs and state/session.rs save, and only remove an autosave this window wrote.

## Docs & ADRs to update
docs/reference/troubleshooting.md if the recovery wording changes.
