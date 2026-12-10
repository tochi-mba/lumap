---
id: opt-sources-worker-pool-and-lifecycle
title: Add persistent source worker pool, diff source reloads, rest hidden widgets, and recycle buffers
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/lib.rs, crates/lumap-sources/src/companion.rs, crates/lumap-sources/src/banner/mod.rs, crates/lumap-sources/src/video/mod.rs, crates/lumap-sources/src/spout.rs, crates/lumap-sources/src/room_edges.rs, crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-sources/src/live_input/device_status.rs]
depends: []
added: 2026-12-10
---
Replace per-frame OS thread spawning in Frame::from_fn_shared with a persistent worker pool and buffer recycling. Diff Editor::reload_sources to preserve unchanged open sources instead of respawning ffprobe/ffmpeg, skip cached static sources in SourceSet::poll_shown, and scope Step 3 Content polling. Implement rests() for CompanionFrameSource (removing when disabled, caching fonts, capping FPS), BannerSource, SequenceSource, and ArcadeFrameSource; gate speed == 0 generators/edges and per-minute clocks; add buffer recycling for VideoSource, SpoutReceiver, RoomEdgesSource, and Canvas; use Arc<AlbumArt> and generation-checked SystemReadings.
