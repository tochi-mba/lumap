---
id: snap-to-edges-shows-what-it-will-do
title: Snap to edges shows what it will do before it does it
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/canvas_menu.rs]
depends: []
added: 2026-12-22
---
Left by the rewrite of 2026-12-22: no preview of the sides that would move, and no result on the single-surface card. On the owner's tuned scan the new rule mostly leaves sides alone because rival edges lie 10 to 20 projector pixels apart; a real room must show whether that is too careful.

## Docs & ADRs to update

- docs/rig/scan.md where Snap to edges is explained.
