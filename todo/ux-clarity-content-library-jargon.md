---
id: ux-clarity-content-library-jargon
title: Content library and source settings: hide protocol jargon, clarify full-wall FX, fix stale step names
status: open
priority: 2
area: content
files: [crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-13
---
Room FX tiles ignore the "Apply to <surface>" target and create a full-wall layer; label them "Full wall". In + Add, make created sources apply, or show a toast. Collapse secondary look categories in the All view; move Spout and Frame folder under + Add advanced. Allow 2-line tile labels. Show friendly room feature names (not feat-03). Hide the raw OSC paths and inline MIDI chips in Starter mode (source_settings.rs). Show the file name instead of the full path. Add an Open Settings button when ffmpeg is missing. Replace every stale "step 1, Setup" string with Rig (map_inspector.rs:344,356, room.rs:79, roomview.rs:38,95). Outliner: Rename group, and say "layer order" instead of Z-order.

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
