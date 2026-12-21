---
id: drop-a-photo-on-a-surface
title: Drop a photo on the door and it fills the door
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/steps/content_drop.rs]
depends: []
added: 2026-12-21
---
Today a dropped photo covers the whole projector, wherever it was dropped, and seven steps later it is on the door. After photos-and-films-are-never-stretched: the surface under the pointer lights up and takes it; Add media goes on the selection as the docs say; several files ask 'One after another' or 'One on each surface'; a drop in a live show says why nothing happened; relinking a photo to a film changes its kind (frame_actions.rs changes only the path); Ctrl+V pastes a picture; the fit controls are shown and the free crop is folded. The numbers and maths are in library-audit-media-2026-12-21.md in the session notes (audit of 2026-12-21: 2 out of 5).

## Docs & ADRs to update

docs/design/media.md.
