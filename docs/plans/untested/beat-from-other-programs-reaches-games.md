# A game hears the beat of music another program plays

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-core/src/game/spatial_audio.rs`: `LiveAudioFeatures::heard`.
- `crates/lumap-session/src/state/game.rs`: `Editor::live_audio_features` takes the outside music
  when lumap's own sound is silent and the show's `outside_music` switch is on.
- `crates/lumap-app/src/editor/live_camera_osc.rs`: sends `/lumap/stage/audio/heard`.
- `crates/lumap-app/src/editor/panels/steps/game_dev_ui.rs` and `game.rs`: the line and the button
  in the developers' fold, and the notice about an app that blocks being heard.
- `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs` and `docs/reference/osc.md`
- `examples/touchdesigner-starter/lumap_touchdesigner.py`: the `heard` channel.
- Tests in `state/game_tests.rs`, `editor/live_tests.rs`, `editor/live_camera_osc.rs` and
  `editor/ui_tests/game_tests.rs`.
- `docs/developers/game-kit.md`, `unity.md` and `touchdesigner.md`

## Tests written

- `a_game_hears_another_program_only_when_asked_and_while_lumap_is_silent`
  - `cargo nextest run -p lumap-session a_game_hears_another_program`
- `a_program_that_blocks_being_heard_gives_a_game_no_beat`
  - `cargo nextest run -p lumap-session a_program_that_blocks_being_heard`
- `a_game_gets_the_beat_of_another_program_s_music_and_is_told_when_it_stops`
  - `cargo nextest run -p lumap-app a_game_gets_the_beat_of_another_program`
- `the_developers_fold_turns_on_the_beat_of_other_programs_and_says_when_one_blocks_it`
  - `cargo nextest run -p lumap-app the_developers_fold_turns_on_the_beat`
- Changed: `vision_osc_throttles_audio_emits_layout_on_change_and_places_sound` expects the fourth
  message.
  - `cargo nextest run -p lumap-app vision_osc_throttles_audio`
- Run and passed here: `python -m unittest tests/lab/test_touchdesigner_starter.py`

## To check by hand in the app

- Interactive, For game developers: the line and **Listen to other programs**; pressing it ticks the
  switch on the music card in Perform, and Undo takes it back.
- With Game Mode on and music playing in a browser, the OSC monitor shows beat, energy, bands and
  `heard 1`; pausing the browser shows zeros once.
- Playing a song in lumap over it turns `heard` to 0.
- With the show locked live the button is grey and says why.

## To check on the real rig

- On Windows, how late a heard beat reaches the game. It has not been measured; the guide says so.
- An app that blocks being heard: the notice in the fold, and beat 0 at the game's end.

## Least sure of

- With the game's port open but no Spout picture, no camera and nothing else moving, lumap may draw
  few frames, and these messages go out once a frame. A song of lumap's asks for every frame
  (`show_busy`); outside music does not. The asking is in `frame.rs`, a held file.
- An app that blocks being heard still sends its loudness as energy when the system's meter knows
  it. Only the beat is held back.
- The music card says "The sound is never saved or sent". That stays true, but the beat and the
  loudness of other programs now go to the game's address when Game Mode is on and that address is
  allowed. The button's hover text and the guide say it; the music card does not.

## Left on the to-do

- The delay of heard beats in milliseconds.
- A frame for outside music while a game listens, as above, if the check by hand shows it is needed.
- `docs/ordinary-names.txt` is held by another crew. It may need the label
  `Listen to other programs`.
- `cargo xtask docs` has to write the site's pages again.

## Changelog line

- A game now gets the beat and loudness of music another program plays, such as Spotify, when lumap listens to it, and is told that the beat is a heard one.
