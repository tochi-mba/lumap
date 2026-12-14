---
id: audio-reactive-inspector-toggle
title: Inspector switch and library badge for a generator's audio_reactive
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/panels/source_settings.rs, crates/lumap-app/src/editor/ui_tests/slider_tests.rs]
depends: []
added: 2026-12-14
---
Generators gained `audio_reactive` (`/source/<id>/audio_reactive`, off by default): OSC, MIDI and cues reach it, but the source inspector has no checkbox for it yet (panels were being reworded by another worker when it landed). Add a labelled checkbox *Move with the music* under the generator's speed and tint in `source_settings.rs` (an undoable SetSourceKind edit like speed), a MIDI-learn toggle beside it, and a kittest that ticks it and sees the project's flag flip. Done: the box shows for every generator, ticking it makes the source reactive, undo puts it back.
