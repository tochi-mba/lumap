---
id: sound-probes-off-the-frame
title: Ambient sounds and surround songs start without waiting for ffmpeg on the frame thread
status: open
priority: 1
area: audio
files: [crates/lumap-sources/src/audio/mixer.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (updater, installer, subprocesses). Every ambient sound is decoded whole by ffmpeg on the frame thread at each start (ambient_sound.rs 548 to mixer.rs 951 to sink.rs 63-96): decode on the bake thread. Surround rigs run ffprobe on the frame thread at every song start and seek, no timeout (mixer.rs 768, feed.rs 124-139): probe once off-thread and cache. ffplay -version runs on the frame thread at first music and after every reload_sources (mixer.rs 730-736, app jukebox.rs 335-339): ask once at start-up. Off-thread probes (song probe and decode, ambient bake, camera list, encoder list) have no timeout: run_with_timeout. Check what the companion-speech fix already moved.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
