---
id: put-back-save-without-other-edits
title: A put-back's scan agrees with the autosave and survives Save As to a new place
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/put_back_keep.rs, crates/lumap-session/src/scan/store.rs]
depends: []
added: 2026-12-20
---
A repair no longer saves other unsaved edits: the show is saved with it only when nothing else was unsaved, otherwise the carried scan (and the one an Undo or Redo of the repair brings back) is written at the person's next save, and a camera-only repair follows Undo too. Two gaps are left. The autosave (crash recovery) can hold the moved surfaces while the scan folder still holds the old scan until that save: recovering it would move the surfaces twice at the next check; keep the pending scan beside the autosave, or note in it which scan it goes with. And ScanStore::relocate changes a scan's folder only through Arc::get_mut, which fails while put_back_keep.rs holds the scans it follows: after Save As to another folder a pending write still goes to the old folder. Write to the folder the output names at the moment of writing, or relocate by rebuilding the Arc.

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md; CHANGELOG.md if a person would notice.
