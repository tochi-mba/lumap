---
id: now-playing-widget
title: Now-playing widget (track, volume, visualizer) for ambient shows
status: open
priority: 2
area: sources
files: []
depends: []
added: 2026-12-09
---
Add a built-in ambient widget (`now_playing` / media) that shows what is currently playing on the laptop, the current system volume, and an optional live audio visualizer.

- Partial WIP already exists in `scratchpad/wwt` (`crates/lumap-sources/src/live_input/media.rs` and `crates/lumap-core/src/project/widgets.rs`).
- Wire it into `lumap-sources`, `lumap-core` (`SourceKind`), `lumap-app` inspector/ambient menu, `docs/manual.md`, and `CHANGELOG.md`.
- Show track title, artist, album art (optional), current volume bar/level, and a subtle reactive visualizer that respects `peak` brightness caps.
