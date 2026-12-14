---
id: ux-clarity-content-library-jargon
title: Content library: + Add feedback, fold secondary looks, an advanced fold, 2-line tile labels
status: open
priority: 2
area: content
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_drop.rs, crates/lumap-app/src/editor/panels/steps/content_previews.rs]
depends: []
added: 2026-12-13
---
What is left of the 2026-12-13 clarity audit for the content library (the Full wall pill, friendly
room feature names, the Starter-mode source settings, file names, Open Settings for ffmpeg, the
stale "step 1, Setup" strings and the outliner's Rename group and layer order are done). These
touch the library's structure, which another change was reworking at the time:

- In + Add (`content_drop.rs` `header_add_menu`), a created source (Mote Pet, 3D Illusion, Spout
  receiver, generator) should apply to the Apply to target, or at least say where it went
  (a status/toast: "Added pet-1: drag it onto a surface").
- Fold the secondary look categories in the All view so the first screen is not a wall of tiles.
- Move "Add frame folder..." and "Spout receiver" under an Advanced submenu of + Add (and the
  "New Spout sender" row of Project Media under a fold), keeping both reachable.
- Allow tile labels to wrap to two lines instead of truncating (`content_previews.rs` tiles).

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
