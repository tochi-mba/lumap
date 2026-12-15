---
id: making-a-show-never-stops-a-running-one
title: A show being made never stops the one that is running
status: open
priority: 1
area: music
files: [crates/lumap-session/src/state/music.rs, crates/lumap-session/src/state/reconcile.rs]
depends: []
added: 2026-12-15
---
What is wrong: **A show being made can stop the show that is running.** Seen. Listening takes a
while, and nothing stops you going live meanwhile. Do that and press GO, and when listening ends
`finish_show` calls `cue_stop()` (`music.rs:597`): cues and song stop in front of people. Only
then does it try the edit, which a live show refuses (`reconcile.rs:36`), so nothing was gained
and nothing is said. In the same way songs still being read when the show goes live are lost while
the status line says "Added 1 song to the music" (`music.rs:468` refuses, 630 says it anyway).
*Fix:* in `finish_show`, return early when `show_mode`, and hold the finished report until the
show is unlocked: "The new show is ready. It waits until you unlock." Stop the old show only after
the edit was accepted. In the songs branch use the result of `edit_soundtrack`. Two tests with the
fake player: live with a song playing, a late report arrives, the song still plays.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.
