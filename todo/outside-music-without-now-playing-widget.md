---
id: outside-music-without-now-playing-widget
title: Music played outside lumap moves the looks only while a Now Playing widget is drawn
status: open
priority: 3
area: ambient
files: [crates/lumap-sources/src/now_playing/mod.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-session/src/state/editor_ops.rs]
depends: []
added: 2026-12-14
---
SourceSet::outside_peak reads the OS output meter only from a NowPlayingSource that is being drawn (FrameSource::outside_peak, None while it rests), so a show with no Now Playing widget on a surface never moves its audio-reactive looks to Spotify or a browser. Add a setting (off by default: the meter runs a hidden PowerShell on Windows) under the show's sound settings, 'Move the looks with music from other apps', that keeps one SystemMediaFeed open in the editor and hands its peak to Editor::hear_music when no widget does; share the one reader with a Now Playing widget rather than opening a second. Done: with the setting on and no widget, a FakeMedia feed's peak alone gives AudioPulse beats (session test), and the reader closes when the setting goes off.
