---
id: better-ears-for-songs
title: Beats, bars and metre that are right more often, and lumap knowing when they are not
status: open
priority: 2
area: music
files: [crates/lumap-sources/src/audio/listen.rs, crates/lumap-app/src/editor/panels/steps/beat_strip.rs, crates/lumap-core/src/autoshow/mod.rs, crates/lumap-core/src/beatmap.rs, crates/lumap-session/src/room/signals.rs, crates/lumap-sources/src/showmaker.rs, installer/fetch-models.ps1]
depends: []
added: 2026-12-15
---

What is wrong: **A song without a clear beat is a dead end that says nothing.** Seen. `listen`
returns tempo 0 (`listen.rs:281`); that is kept as heard, the card prints "0 BPM"
(`beat_strip.rs:233`), and `moments` gives the whole song one unchanging scene
(`autoshow/mod.rs:224`). x2 and x0.5 do nothing (`beatmap.rs:58`). *Tap BPM* lays exactly one bar,
because first and last bar are both zero (`beatmap.rs:93`). *Fix:* this task and
`the-parts-of-a-song`; until then say "No clear beat: scenes change by loudness" and change scenes
on loudness alone.

What is wrong: **A wrong "one" cannot be put right, and tapping makes it worse.** Seen. The only
tools are x0.5, x2 and *Tap BPM*. Nothing says "the bar starts here". Tapping throws away the bars
that were heard and lays even ones at the tapped tempo (`beatmap.rs:89`), so a one per cent tap
error is about 2.4 seconds after four minutes, and when the taps fell is ignored. x0.5 keeps bars
1, 3, 5 whether or not those are the strong ones (`beatmap.rs:69`). Every tap after the third is
its own undo step. *Fix:* this task and `the-song-strip`.

What is wrong: **Only four beats to the bar, one tempo for a whole song.** Seen. `listen.rs:253`
and 304, `beatmap.rs:18` and `room/signals.rs:139` all fix four. A waltz gets its changes in the
wrong place all night. One tempo between 60 and 180 with a pull towards 108 (`listen.rs:16`) will
halve fast drum music and lose a song that changes speed. The beats themselves are found
(`listen.rs:324`) and then thrown away: `showmaker.rs` keeps only tempo, bars and loudness, and
`known_beat` makes four even beats out of each bar.

The plan: Better ears for files.

**What.** Beats, bars and metre that are right more often, and lumap knowing when they are not.
**Why the user would notice.** Waltzes, fast drum music and songs that speed up work. Fewer wrong
"ones".
**How.** Step one, own arithmetic: decode at 22 050 Hz, the spectrum of the Beat This! paper (1
024 window, hop 441, 128 bands), rises in four band groups, tempo as a path through time instead
of one number, and the bar chosen among 3 and 4 beats and every starting beat from chord change
(12 notes), kick and loudness. Keep in `SongBeat`: `beats`, `per_bar`, `sure` (how far the best
answer beat the second), all with serde defaults. `known_beat`, `scaled` and `at_bpm` then use the
kept beats. Step two, optional: the small Beat This! model through `tract-onnx`, which lumap
already ships for hands, fetched and pinned as the hand models are in
`installer/fetch-models.ps1`, with its spectrum computed in Rust; run on the show maker's thread
in 30-second pieces; use step one when the model file is missing or `sure` is higher there.
**Files.** `listen.rs` (split into a folder), `showmaker.rs`, `beatmap.rs`, `room/signals.rs`,
`autoshow/mod.rs` (groups by bars, not by fours of beats), `installer/fetch-models.ps1`,
`models/NOTICE.txt`.
**Needs.** For step two: a conversion of the small checkpoint (only the large one was found
converted), a check that tract runs its parts, its time on the laptop, and the owner's judgement
on the training-data note.
**Risk and fallback.** Step one alone removes this task and has no licence question.
**Done when.** Made test songs: kick on every beat with chords on one; 3/4; 174 with half-time
snare; 100 drifting to 108; no drums; each with the first beat right and `sure` low only for the
last. An ignored test prints the result for the owner's own songs, beside the model's. **Size**
medium for step one, medium for step two. **Value** 4. **Sure** 4 and 3.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/show-maker.md` -- automatic show planning, song structure, and transitions.
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-better-ears-for-songs.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
