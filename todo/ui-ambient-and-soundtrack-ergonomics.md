---
id: ui-ambient-and-soundtrack-ergonomics
title: Reflow Ambient piece rows for 310px panels and add drag-reorder and progress to Music/Show Maker
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/ambient.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: []
added: 2026-12-10
---
Reflow ambient.rs piece rows into a clean 2-line card layout so surface label, opacity slider (with numeric %), style picker, Sound, Settings, and Remove never clip horizontally inside a 310px panel. Add drag-to-reorder on Music tracks (matching cues), a playback progress bar and active-track indicator, explicit disabled reasons plus generated scene summary in Show Maker, an Open recordings folder button in record.rs, and hover tooltip plus inline lamp-color picker on cue lamp swatches in show.rs. Done when Ambient, Music, Show Maker, and Recording rows fit 310px panels without horizontal clipping and give clear playback/generation feedback.
