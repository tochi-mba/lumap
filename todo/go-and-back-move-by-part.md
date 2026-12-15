---
id: go-and-back-move-by-part
title: GO and Back move by part of the song, never by hit, and never reopen the song
status: open
priority: 1
area: music
files: [crates/lumap-core/src/autoshow/mod.rs, crates/lumap-session/src/state/music.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-sources/src/jukebox.rs, crates/lumap-core/src/cues.rs, crates/lumap-control/src/web/wire.rs]
depends: []
added: 2026-12-15
---
What is wrong: **In a made show, Back gets stuck and GO throws the song about.** Seen. A hit is
two cues, "Hit" with no wait and "Fall" (`autoshow/mod.rs:689`). Back goes to the cue before the
live one (`music.rs:118`): from "Fall" that is "Hit", which leads straight on to "Fall" again. So
once in a loud passage Back can be pressed for ever and only restarts that bar. GO and Space go to
the next "Hit", offered as "Next: 12 - Hit" (`bus.rs:63`), although the running order folds hits
away. Each of them also calls `start_music` (`music.rs:320`) -> `jukebox.rs:313` `play`, which
stops the song and opens it again, where `seek` (387) would move it without a gap. *Fix:* this
task.

The plan: GO and Back move by part.

**What.** GO, Back, Space, the phone and the pads move between scenes; hits are never a stop.
**Why the user would notice.** Back goes back. The next-cue line says "Next: Wildfire at 1:12",
not "Hit".
**How.** Give `Cue` an optional `role` (`part`, `hit`, default none, which means a stop as today).
The show maker writes it; for older shows treat a made "Hit" or "Fall" as `hit`.
`CueRunner::next_stop` and `prev_stop` skip `hit`. Back works as in any music player: more than
two seconds into a part goes to its start, less goes to the part before. When the target is on the
running timeline and the song plays, go through `seek_show`, which moves the song in place,
instead of `start_music`; keep `play` for a cold start. The follow-ons stay as they are.
**Files.** `cues.rs`, `autoshow/mod.rs`, `music.rs` (`cue_back`, `cue_go_next`, `start_music`),
`bus.rs`, `crates/lumap-control/src/web/wire.rs` for the next name.
**Needs.** Nothing.
**Risk and fallback.** A list of the owner's own cues must behave as before: default role,
existing tests.
**Done when.** From the middle of a run of hits two Backs reach the scene before, the fake player
saw seeks and no second start. Visible: no gap in the song. **Size** small. **Value** 5. **Sure**
5.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.
