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

- A game now gets the beat and loudness of music another program plays, such as Spotify, once you press *Listen to other programs* for it, and is told that the beat is a heard one. lumap asks for that press again every time you open a show.

## Second reading

Read 2026-12-22 by an agent that did not write it. Read only: nothing was compiled or run but
rustfmt (clean), `todo.py check` (well formed) and the TouchDesigner script's tests (9 pass). No
code was changed.

**This change sends something new out of lumap**: the beat, the loudness and three bands of what
other programs play, up to 30 times a second. All of these have to be on:

| Switch | Default | Who can turn it on |
|---|---|---|
| `outside_music` | off | the music card, the new button, **a show file**, and `/music/outside` from OSC, MIDI, the full phone remote, a rule, MCP, an assistant or the lab |
| `game.enabled` | off | the Game card, **a show file**, and `/game/enabled` from the same places |
| `game.stream_vision` | **on** | the Game card, a show file, `/game/stream_vision` |
| `game.osc_port` not 0 | 9001 | the Game card, a show file |

**Where it goes.** `game.osc_host` is in the show file and can name any computer. To this computer
nothing is asked. Another computer needs a yes here (`game_messages_may_go`), kept for every show.

**Why it goes back.** Both switches are fields of the show, and opening one does not turn them off:
`ShowConsents` covers the companion's camera, the microphone and a widget's internet only.

1. A show from somebody else with both on starts listening when it is opened, and sends to a
   program on this computer. Nobody here switched anything on.
2. If that show names a computer that already had a yes, it goes there too, with no new question.
   That yes was to "where the camera sees people and hands, and what the controllers do": the
   sentence in `private_here/addresses.rs` does not mention sound, for a new question either.
3. `/music/outside 1` from the network, a full phone remote or MCP does the same in an open show.
   `owner_only_address` does not cover it, and `Role::Full` may set everything.

Listening because a show says so is older than this change. Sending what is heard is new.

**What would make it ready** (built and reviewed, not written-first: it is OSC and consent):

- Send another program's sound only after a yes from a person at this computer, never from the
  show file or a parameter. The smallest is a value of the running editor, not saved, that only the
  button in the developers' fold sets, and that a newly opened show clears. Kept yeses belong in
  `ShowConsents`. `outside_audio_features` then asks for that as well as `outside_music`.
- Name the sound in the question about another computer (`addresses.rs`, held by the first crew),
  and do not count a yes given before that for it.
- Tests: a show opened with both switches on sends no `/lumap/stage/audio/*` of another program,
  and neither does one after `/music/outside 1` through `handle_control`.

**"The sound is never saved or sent"** is on the music card (`panels/steps/soundtrack.rs`) and in
`docs/perform/music.md`. No samples leave, but a person would take it to mean that nothing about
the sound does. The smallest honest wording: "lumap listens only while this is on. The sound is
never saved or sent. A connected game gets its beat and loudness." Neither file is on the held
list; the words belong with the reworked change, so they were not edited here.

**Also checked.**

- `vision_osc_throttles_audio_emits_layout_on_change_and_places_sound`: 4 messages for 3 is a true
  consequence. `heard` goes out with the other three each time, and the test also checks its
  address and value. The throttle, the one-time zeros and the bands are checked as before.
- `crates/lumap-control` is untouched, and so is every other held file.
- `docs/reference/osc.md` is generated from `osc_addresses.rs` (`docs_reference.rs`) and the new
  row agrees with the table. The TouchDesigner script's new line has one name for one number, as
  its test asks.
- Names, signatures and the one other literal of `LiveAudioFeatures` agree with the source. The
  timing test holds by hand: 8 beats, each on a frame that sends.
- An app that blocks being heard gives beat 0 but still sends its loudness, as the writer says.
- The new UI test opens the real system listener for a moment before the fake takes its place.

Verdict: send back (a show file, OSC, the full phone remote or MCP can make the beat and loudness of other programs leave lumap with nobody at the computer having switched it on)

## Rework after the second reading

Written 2026-12-22. Not built, not run. Where this section and the ones above differ, this one is
what the code does.

What is heard from other programs goes to a game only after a person here pressed **Listen to other
programs** in this run of lumap.

- `crates/lumap-session/src/state/heard_for_games.rs` (new): `sends_heard_music`,
  `send_heard_music`, `stop_sending_heard_music`, `game_on_another_computer`. The yes is
  `GameDev::heard_yes` (`state/game_dev.rs`): in no file, with no parameter address.
- `state/game.rs`: `outside_audio_features` asks for that yes, not for `outside_music` alone.
  Without it `live_audio_features` answers as it did before the first commit.
- The yes is over when an editor takes another's place (`adopt_services` in `state/control.rs`: open,
  new, demo, playlist, first light, the party both ways), when a draft is brought back
  (`consents_from_draft` in `state/consent_keep.rs`) and when lumap stops listening (`hear_music` in
  `state/editor_ops.rs`). It is for one address and port: a show that then names another place needs
  another yes. A game on another computer needs `game_messages_may_go` as well, as before.
- `panels/steps/game_dev_ui.rs`: the words above the button say what a press sends, and name the
  other computer when there is one. While it is on, the fold says so and has **Stop sending what
  other programs play**, which works while the show is live too. The press goes through
  `refuse_all_but_a_person`, the check the show's own questions use, so the lab is told no and a phone
  that has the pointer is too.
- `panels/steps/soundtrack.rs` and `docs/perform/music.md`: the lead's words, with "only after you
  press" added, because the music card's switch alone sends nothing.
- `docs/developers/game-kit.md`, `unity.md`, `touchdesigner.md`.

Tests:

- `a_show_that_listens_gives_a_game_nothing_heard_until_a_person_says_yes`
- `a_draft_brought_back_needs_a_yes_of_its_own`
- `no_controller_rule_or_assistant_can_send_what_is_heard`
- `the_yes_ends_with_listening_and_counts_for_one_place_only`
  - `cargo nextest run -p lumap-session heard_for_games`
- `a_sent_show_sends_a_game_nothing_of_other_programs_before_a_yes`
  - `cargo nextest run -p lumap-app a_sent_show_sends_a_game_nothing`
- `the_lab_cannot_let_a_game_have_what_other_programs_play`
  - `cargo nextest run -p lumap-app the_lab_cannot_let_a_game_have`
- Changed to give the yes first: the four of the first commit, by the same names.

To check by hand:

- The fold with Game Mode on and music in a browser: nothing under `/lumap/stage/audio/` in the OSC
  monitor until the button is pressed, then `heard 1`; zeros once after *Stop*.
- Ticking only the music card's switch sends nothing.
- Opening the same show again: the button is back.

Least sure of:

- The lab test finds the button in the lab's tree after it scrolled into view, and nothing else holds
  the lab's click up (the person's last press is set to a minute ago for that).
- An assistant that works the computer through the system's own mouse is not told from a person by
  any control in lumap.

Needed in held files:

- `state/private_here/addresses.rs`: the question about another computer says "where the camera sees
  people and hands, and what the controllers do". It should name the sound too, for example "and,
  if you press Listen to other programs, the beat and loudness of what this computer plays". Nothing
  is sent on that yes alone, so this is only about words.
- `docs/ordinary-names.txt` may need `Stop sending what other programs play` too.
- `lab/plugin.rs` (not held): `ONLY_A_PERSON` tells the lab to press *Ask me later*, which is not
  there for this button. It was left, since other controls share it.
