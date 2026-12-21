---
id: saved-spot-scans-copied-on-apply
title: A show started from a saved spot gets its own copy of the scans
status: open
priority: 2
area: app
files: [crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. A show with no file started from a saved spot uses the library's absolute scan folder (session mappings.rs about 463-465, apply_to_project), so close-up merges, camera shifts and reorients (scan/data.rs save_derived, rederive_after_transform) write into the saved room. Copy on apply into a fresh folder. Also: undo after taking a scan in cannot bring back the old folder's files, and a stop between the two renames of folders::swap_in leaves <id>.going until the next scan; load should put it back.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
