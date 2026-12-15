---
id: looks-on-the-beat
title: Pulsing looks change on the kick, every time, from the first GO
status: open
priority: 1
area: music
files: [crates/lumap-core/src/autoshow/looks.rs, crates/lumap-sources/src/phase.rs, crates/lumap-sources/src/generator/looks.rs, crates/lumap-session/src/state/music.rs, crates/lumap-core/src/autoshow/mod.rs, crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/pulse.rs, crates/lumap-session/src/room/signals.rs]
depends: []
added: 2026-12-15
---
The beat count asked for in todo/looks-know-hour-beat-and-dial.md is this one: build it here.

What is wrong: **The looks with a pulse run at the song's speed but never on its beat.** Seen. The
owner sees a disco floor that flashes beside the kick, by a different amount each time GO is
pressed. `autoshow/looks.rs:29` `speed_at` only sets a speed. `phase.rs:47` then counts from
lumap's own clock at zero, and the disco floor changes its tiles at whole steps of that count
(`crates/lumap-sources/src/generator/looks.rs:281`). Nothing ties the count to the song: not GO,
not the song's start, not the wait when a song is heard late (`music.rs:tick_cues` moves only the
cues). So the error is anything up to half a beat, and it creeps because the speed is one average
tempo. Two songs whose tempos round to the same number also share the first one's speed
(`autoshow/looks.rs:39` `source_id` rounds, `autoshow/mod.rs:389` `add_source` keeps the first).
On top of that every made look has music turned off (`autoshow/looks.rs:74`, `audio_reactive:
false`), although step 5 knows the exact beat. The manual promises that these looks "run at the
song's tempo", which is true and not what anyone hears in it. *Fix:* this task.

The plan: Looks locked to the beat.

**What.** Looks with a pulse take their place in the cycle from the song, not from lumap's clock.
**Why the user would notice.** The floor changes on the kick, every time, from the first GO.
**How.** `AudioPulse` gains `beats: f64` (beats since the song began; the whole part counts, the
fraction is the place in the beat), `in_bar: u8` and `known: bool`. `known_beat` fills them. A
generator gains an optional `beats_per_cycle` (serde default none, so no schema bump); the show
maker sets it from `Ink::cycle`. When it is set and `known` is true, the look's time is `beats /
beats_per_cycle * seconds_per_cycle`; otherwise the clock as today. Because it is a pure function
of the song's place, pause, scrub, GO and a late song are right without more code. When the beat
becomes known mid-look, slide there over one beat if the look is lit, at once if it is dark. Above
180 beats a minute use two beats to a cycle, which keeps the three-a-second limit. One source per
look, not per rounded tempo. Let the looks that answer music in their own way
(`generator/mod.rs:160` `moving`) have it on in made middle and loud scenes.
**Files.** `crates/lumap-sources/src/pulse.rs`, `generator/mod.rs`, `phase.rs`;
`crates/lumap-session/src/room/signals.rs`, `pulse.rs`; `autoshow/looks.rs`; project `SourceKind`.
**Needs.** Nothing. The looks audit (`looks.md`) also asks for a beat count: make it this one.
**Risk and fallback.** A wrong first beat now shows more clearly; whole-beat looks do not care,
bar-long ones do, so `the-song-strip`'s *This is one* should follow soon. No song known: exactly
today's picture.
**Done when.** With the fake player and two songs at 119.6 and 120.4, the second heard 0.4 s late,
the disco floor changes within one frame of every kept beat for four minutes, also after a scrub.
Visible: the floor and the kick are one thing. **Size** medium. **Value** 5. **Sure** 5.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.
