---
id: overhaul-p7-mixer-autoshow-setlists
title: Migrate Jukebox to MixedAudioOut, add drag-drop audio, persisted Score timeline & Setlists
status: open
priority: 3
area: show
files: [crates/lumap-app/src/editor/jukebox.rs, crates/lumap-app/src/editor/showmaker.rs, crates/lumap-app/src/editor/state/music.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-app/src/editor/panels/steps/playlist.rs, crates/lumap-core/src/playlist.rs, crates/lumap-sources/src/audio/mixer.rs]
depends: [overhaul-p7-perform-console-livelock]
added: 2026-12-12
---
Upgrade Soundtrack playback, Autoshow transparency, and Multi-Show Setlist persistence.

What & Why:
- Dropping audio files onto lumap fails with `unsupported file type` (`editor/mod.rs:539`); `Jukebox` spawns `ffplay` subprocesses without pause, seek, volume, VU meters, or continuous clock sync despite `MixedAudioOut` existing in `mixer.rs`; `ShowMaker` discards analyzed `Score` after build (`state/music.rs:355`), gives no BPM (`x0.5`/`x2`/Tap) or beat/energy timeline, zeroes user surfaces (`autoshow/mod.rs:674`), pollutes Map/Content/Palette/Remote with `show-*` items, highlights the wrong crossfading song (`soundtrack.rs:74` vs `track_at`), and `Playlist::to_toml()` is never wired to save/restore playlists.

Changes:
1. Route dropped audio files (`.mp3`/`.wav`/`.flac`/`.m4a`/`.ogg`) straight to `add_songs`; fix `soundtrack.rs:74` to use `Soundtrack::track_at`.
2. Migrate `Jukebox` onto `MixedAudioOut` enabling `/music/volume`, pause/resume, scrub seek, blackout mute ramp, continuous clock sync, and stereo VU peak telemetry.
3. Persist `Score` (`BarEnergy` + BPM) per soundtrack, render an interactive Beat & Energy Strip (`x0.5`, `x2`, Tap BPM, scrub playhead, `"Keep my surface content"`, dirty rebuild badge), and filter `autoshow::is_made` items from Map/Content/Palette/Remote by default.
4. Wire `.lumap-setlist.toml` save/open (`Playlist::to_toml`/`from_toml`), unify `PlaylistPhase::Countdown` onto projector outputs, and surface Setlists in `LIVE LOCK`.

Done looks like:
- Tests verifying audio drag-drop, `MixedAudioOut` Jukebox pause/seek/volume/VU/blackout-mute, persisted `Score` reuse, and `.lumap-setlist.toml` save/load parity.
