---
id: cue-edits-keep-the-rest-in-time
title: Touch one cue of a made show and every other cue stays in time
status: open
priority: 1
area: music
files: [crates/lumap-session/src/state/music.rs, crates/lumap-session/src/state/control.rs, crates/lumap-core/src/autoshow/rebuild.rs, crates/lumap-core/src/cues.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/cue_menu.rs]
depends: []
added: 2026-12-15
---
What is wrong: **Storing, deleting or moving one cue stops or shifts the rest of a made show.**
Seen. After *Make the show* the first cue is selected (`music.rs:603`). *Store this look* then
puts a cue in second place that waits for GO (`control.rs:214`, `follow_seconds: None` at 224).
The show stops there and the song plays on over a frozen picture. *Delete cue* (`control.rs:249`)
pulls every later cue earlier by that cue's length, and *duplicate* (315) pushes them later;
moving (275) swaps lengths. Everything after the edit is off the beat for the rest of the night,
and nothing says so. The code that puts a list back on its times exists (`autoshow/rebuild.rs:165`
`chain`) but only *Rebuild cues on this track* uses it. *Fix:* this task.

The plan: Edits that keep the rest in time.

**What.** Store, delete, move, copy or retime one cue of a running list and every other cue stays
where it was in the song.
**Why the user would notice.** They can touch a made show without breaking it.
**How.** Move `chain` from `autoshow/rebuild.rs` into `cues.rs` as `edit_timeline(cues, f)`: read
each cue's time with `start_times`, let `f` change a list of (time, cue), sort, write the waits
back. Delete gives the gap to the cue before. Store on a running list puts the cue at the playhead
(or the selected cue's time plus a bar), moved to the nearest bar if one is within half a second,
and leads on to what came next. Moving puts it at the dropped place's time. Cue values that set
every made layer get the stored look's values as today. The menu says what happened: "Stored at
1:12. The rest stays in time." A cue that should wait for GO is asked for by name: *Wait here for
GO*, which also holds the song. Select nothing after *Make the show*, so nobody stores into second
place by accident.
**Files.** `cues.rs`, `autoshow/rebuild.rs`, `control.rs`, `music.rs:603`, `show.rs`,
`cue_menu.rs`.
**Needs.** Nothing. **Risk and fallback.** Lists that do not run themselves keep today's
behaviour.
**Done when.** A property test: for any single edit, every untouched cue's time is unchanged.
Visible: the last scene still lands on the last bar. **Size** medium. **Value** 5. **Sure** 5.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.
