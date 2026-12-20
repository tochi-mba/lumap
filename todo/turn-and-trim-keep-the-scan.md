---
id: turn-and-trim-keep-the-scan
title: Trimming the black bars or turning twice does not mark every scan scan again
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/state/reconcile.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (vision and scan). reconcile.rs 139-153 and scan/store.rs 155, 191-194: reorient before sync, and reorient a late result. Also a second camera's turn is never saved (scan/reorient.rs 158-176), found-area names are wiped by every rebuild, and Aim it discards its worker's judge (sighting_aim.rs 433-458).

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md if a person would notice.
