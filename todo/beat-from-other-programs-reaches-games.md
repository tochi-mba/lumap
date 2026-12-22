---
id: beat-from-other-programs-reaches-games
title: A game hears the beat of music another program plays
status: open
priority: 3
area: game
files: [crates/lumap-session/src/stage_kit/mod.rs, crates/lumap-session/src/room_stage.rs, crates/lumap-session/src/pulse.rs]
depends: []
added: 2026-12-22
---
The beat and energy sent to engines come only from lumap's own songs. When lumap listens to the computer's sound, send that beat too.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

What is wanted, in plain words: a game made with the game kit (Unity, Godot, TouchDesigner)
can pulse with the music, because lumap sends it the beat and the loudness. Today that works
only for a song lumap itself plays. When the music comes from Spotify or a browser, lumap
already hears it for its own effects, and the game gets nothing.

Where it lives (checked by grep): what is sent to engines is in
`crates/lumap-session/src/stage_kit/mod.rs` and `crates/lumap-session/src/room_stage.rs`
(the `"beat"` message kind). The beat of outside music is already worked out:
`outside_beats` in `crates/lumap-session/src/state/editor_ops.rs` and the test
`music_played_outside_lumap_gives_beats_while_lumap_is_silent` in
`crates/lumap-session/src/pulse.rs`; listening to the computer's sound is
`crates/lumap-sources/src/now_playing/outside.rs`. Grep for "beat" in `stage_kit/mod.rs`
itself found nothing: find the sender from `room_stage.rs` first.

Done looks like:
- A test plays no song in lumap, feeds outside sound with a steady beat through the fake
  sound input, and reads from the kit's real output (the OSC or stage messages an engine
  gets) beats at the right times and an energy above zero.
- With lumap's own song playing as well, lumap's song wins, as for the room effects.
- When outside sound stops, the game is told (energy 0, no more beats), not left on the
  last value.
- The message says where the beat came from, so a game can tell a measured song from a
  heard one (heard beats are less sure).

UI/UX:
- Nothing new to switch on: it follows the existing choice to listen to the computer's
  sound. If that is off, the *For game developers* fold on the Game Mode card says "Games
  get the beat of lumap's songs only. Turn on 'listen to this computer's sound' for
  Spotify and others." with the button that does it.
- An app that blocks being heard (the notice in `outside.rs`) is said once, in words, and
  the game gets no beat rather than a wrong one.
- For developers: the message's fields in `docs/developers/game-kit.md`, with the added
  delay of heard beats in milliseconds if it is known.
- Nothing appears on the wall; works the same in a show.
- Docs: `docs/developers/game-kit.md`, `docs/developers/unity.md`,
  `docs/developers/touchdesigner.md`; CHANGELOG.

Size: one change.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, w4/game-kit-carries-depth-and-photo): Written 2026-12-22, not built or run: see docs/plans/untested/beat-from-other-programs-reaches-games.md. Two things above are not so: room_stage.rs sends nothing to engines (it is a drawn room for tests), and stage_kit/mod.rs holds no beat; the sender is live_audio_features in state/game.rs and emit_stage_audio in the app's live_camera_osc.rs. Left: the delay of heard beats is not measured.

Note (2026-12-22, crew4-beat-from-other-programs-reaches-games): Reworked 2026-12-22 after the second reading, not built or run: what is heard goes to a game only after a press on Listen to other programs in this run of lumap. See docs/plans/untested/beat-from-other-programs-reaches-games.md.
