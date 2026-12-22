# keys-that-act-in-a-live-show: one table says what every key does in a live show; M mutes all sound and saves nothing; Blackout leaves the music playing

## Files changed

- `crates/lumap-app/src/editor/live_keys.rs` (new): `LIVE_KEYS`, the one table. The handler, the list
  on the live screen, the Keyboard card in Perform and `docs/reference/shortcuts.md` are made from it.
  The row for `B` points at `blackout_key::heed`, which is not changed.
- `crates/lumap-app/src/editor/shortcuts.rs`: in a live show only the acts of the table get past
  `Shortcuts::in_a_live_show`; M and R act while a built-in game runs live; R no longer restarts a
  game live; a held F1, ? or Ctrl+Shift+M counts once (`consume_press`).
- `crates/lumap-app/src/editor/outputs.rs`: R in a projector window restarts no game live.
- `crates/lumap-app/src/editor/playlist.rs`: the mute goes along to the setlist's next show.
- `crates/lumap-app/src/editor/panels/`: `dialogs.rs` (live, the list shows the table alone),
  `show_mode.rs` (*Keys*, *Save show*, the line that says the sound is muted), `widgets.rs`,
  `steps/bus.rs` (*Mute sound*), `steps/controllers.rs` (its own third list of keys is gone),
  `steps/ambient.rs` and `steps/ambient_sections.rs` (hover texts).
- `crates/lumap-app/src/editor/docs_reference.rs`: the page gets the section *In a live show*.
- `crates/lumap-session/src/state/`: `mod.rs` (`show_muted`), `music.rs` (`show_is_muted`,
  `toggle_show_mute`, `dark_or_muted`; the music follows the mute and not the blackout),
  `session.rs` (a show starts with its sound on), `room_audio.rs` and `game_dev.rs` (one line each).
- `crates/lumap-session/src/state/control.rs`: two calls of `sync_music_mute` removed. Others hold
  parts of this file; the hunks are in `handle_control` and `toggle_blackout`.
- Tests: `shortcuts.rs`, `ui_tests/show_tests/live_keys.rs`, `ui_tests/record_tests.rs`,
  `state/music_transport_tests.rs`.
- `docs/reference/shortcuts.md` (written by hand as `shortcuts_page` should make it),
  `docs/ambient/sound.md`, `docs/perform/go-live.md`, `console.md`, `cues.md`,
  `docs/ordinary-names.txt`, `CHANGELOG.md`. The pages of `site/docs` need `cargo xtask docs`.

### The merged text of `shortcuts.rs`

The base's line `let mut k = ...` from the Escape fix and the line added here,
`let k = if live { k.in_a_live_show() } else { k };`, do not compile together: the second `k` is not
`mut`, and `k.escape = false` follows. After both are merged it must read:

```rust
        let k = ctx.input_mut(|i| read_keys(i, typing, game_active, sheet));
        let paste = ctx.input(|i| self.files.paste_keys.heard(i, now));
        let live = self.editor.show_mode;
        let mut k = if live { k.in_a_live_show() } else { k };
```

Everything after it stays as `blackout-always-works.md` gives it: after the `if sheet { ... return; }`
block, `if k.escape && egui::Popup::is_any_open(ctx) { egui::Popup::close_all(ctx); k.escape = false; }`,
then `if k.escape {` with the sheets. Escape is in the table, so the gate lets it through to that text.

## Tests written (name, and the exact command that runs them)

`cargo test -p lumap-app live_keys`

- `live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing_part_1` to
  `_part_4` (changed: they pinned the fault, M writing `ambient.sound` with an undo step; E was
  missing from the list). Without the change M changes the project.
- `of_every_letter_and_digit_only_those_of_the_table_act_in_a_live_show`: all 36 keys in one show.
  It needs `LIVE_KEYS`; with the old M its row in part 1 to 4 is what fails.
- `m_mutes_the_music_once_a_press_saves_nothing_and_ends_with_the_show`: before, M left the music on.
- `b_darkens_the_wall_and_the_music_plays_on`: before, B muted the songs.
- `m_waits_while_a_question_or_the_list_of_keys_is_open`: guards what the base already did.
- `a_held_key_opens_the_list_and_practice_wall_once`: before, each repeat toggled again.
- `the_live_screen_lists_the_keys_that_act_and_saves_with_a_button`: before, there was no button and
  the list showed the editing keys.

`cargo test -p lumap-app the_record_key_records_a_live_show_with_a_game_on`: before, R restarted the game.

`cargo test -p lumap-app shortcuts::`

- `a_live_show_reads_the_keys_of_its_table_and_no_other`: every egui key, bare and with Ctrl.
- `mute_and_record_are_read_while_a_game_runs`: before, neither was read.

`cargo test -p lumap-app the_committed_pages_are_what_the_code_says` (existing): fails if the page
written by hand differs from the code by a character.

`cargo test -p lumap-session music_transport`

- `a_blackout_darkens_the_wall_and_the_music_plays_on` replaces
  `a_blackout_mutes_the_music_and_its_end_brings_it_back_where_the_show_is`, which pinned the fault
  decision D3 names.
- `the_shows_mute_is_live_only_leaves_the_show_as_it_was_and_ends_with_it` and
  `the_shows_mute_silences_the_rooms_own_sounds_too`: the mute did not exist.

## To check by hand in the app

- Go live with a song. M: silence in a moment, the line *The sound is muted. Press M to hear it
  again.* on the bar at the top. M again: the song is where the show is. Hold M: one change.
- *Mute sound* on the safety bus, *Keys* and *Save show* at the bottom. Does the bar still fit a
  small laptop screen?
- B: the wall is dark and the song goes on. *Stop all* silences it.
- With a built-in game on in a live show: R records, the score stays, M silences the game.
- F1 in a live show lists eleven keys, and outside one the whole list.

## To check on the real rig

- M while songs, ambient sound, a game and the companion's voice sound at once: all silent.
- Blackout in the middle of a song, and back: no gap in the music.
- R with the camera: *Recording through the camera.* on the laptop, nothing on the wall.

## Least sure of (cases considered, and choices made)

- **Nothing here was built or run.** The page `shortcuts.md` and the names in `ordinary-names.txt` are
  by hand; their checks are the first to look at.
- *The merge with the Escape fix*: see above, it does not compile without the edit.
- *A computer without lumap's own mixer* (one ffplay a song) cannot mute a song that plays. M stops it
  and the status line says that a cue must be GO'd to start it again.
- *A mute left on*: it ends with the show, and a song that played under it stops (the lead's decision,
  see the end of this file). It is not kept through a crash and a restart either.
- *Blackout* still silences the ambient sound, the room's sounds and a game's. D3 speaks of the music,
  so only the songs play on.
- *The companion's voice* is stopped from `music.rs` once a frame while muted, so a new sentence can
  sound for a moment. Its own files are held by another crew.
- *A safety alert's sound* under the mute was not traced: it is silent if it goes by
  `effective_audio_env`, as it is in a blackout.
- *M from another window*: with a projector window in front only the keys that window reads act.
- *R in a game that is over* in a live show: the wall may still say "press R or Restart game"
  (`crates/lumap-core/src/arcade/words.rs`, the games crew's). *Restart* on the game's banner works.
- *A held Ctrl+S* saves again with every repeat, as before.

## Left on the to-do

- A hold that restarts a game in a live show (decision D3), and the wall's words "press R".
- *Save room spot* closes when a show starts from outside, keeping what was typed.
- The phone's *Mute* and `/ambient/sound` still switch the ambient sound alone, and save it.
- The comments and one test name in `crates/lumap-sources/src/jukebox*` still say "blackout" for the
  mute (the sound crew's files).
- A reviewer who did not write this.

## Second reading 2026-12-22

Read only: nothing was built or run but `rustfmt --check`, `todo.py check` and a script that compares
the table with `shortcuts.md`. egui and egui_kittest 0.37.0 were read in the cargo registry.

### Found and fixed

1. **M silenced a safety alert.** lumap has no alarm tone: the only sounds an alert can make are what
   the owner's rules start, and one that says something (`/companion/say`, *Run during a show* on) was
   cut off by the mute's stop in the same frame. Now what a marked safety source's rule has the
   companion say is finished under M, and a one-shot sound such a rule starts gets past the mute
   (`safety_alert_acts` and `safety_alert_is_spoken` in `quiet.rs`). It goes by source, not by words.
2. **Ctrl+Plus, Ctrl+Minus and Ctrl+0 resized the console in a live show**: egui's own keys, never read by
   `shortcuts.rs`, so no table held them. Off while live, as before outside a show.
3. **A test chime and a speaker's test knock** (a phone, the menu on the wall) sounded under M: they
   ask no gate. One condition each in `room_audio.rs`.
4. The notes under the table left out keys that act: a game's arrows, W, S, D and Enter, and that a
   projector window or the Practice wall's own window reads fewer keys. Added, in the page too.
5. Where the music had to stop, the line said to GO a cue; under the mute that starts nothing. It says
   to press M first.
6. Tests: `the_shows_mute_silences_the_companion_but_never_a_safety_alert` (new, `quiet_tests.rs`);
   the every-letter test also presses Enter, Delete, Backspace, Insert, Home, End, Page Up and Down,
   the arrows, six F keys and egui's four; the unit test also tries Shift, Alt, Ctrl+Shift, Ctrl+Alt.

### Every key that acts live, by reading

| Key | Where it is read | In the table |
|---|---|---|
| `Space`, `M`, `R`, `A`, `E`, `Ctrl+Z`, `Ctrl+S`, `Ctrl+Shift+M`, `?`/`F1`, `Escape` | editor window, `read_keys` then `in_a_live_show` | yes |
| `B` | editor, projector and Practice wall windows, `heed` | yes (its row points there) |
| `Space`, `Escape` | projector windows, `outputs.rs` | yes, by a second reader |
| arrows, `W A S D`, `Space`, `Enter` | editor and projector windows, only with a built-in game on | in the notes |
| `Shift` or `Alt` with a table key | egui ignores them: same act | no, harmless |
| `Ctrl+V` | editor window: only says that nothing can be added live | no |
| `Ctrl+Shift+D` | projector window: only says that the windows stay open | no |
| `Tab`, `Space`/`Enter` on a focused control, digits and arrows in a number box | egui | "While you type" |
| `Alt+F4` | the system: *A show is running* | no |

Not live: `F8` (companion studio), the storyboard's arrows and Enter (`!locked`), the canvas, handles,
first-light, palette, song strip and day strip, none of which `live_frame` draws. While anything has
the keyboard, only `B`, `Ctrl+S` and `Ctrl+Shift+M` act; that is the base's.

- **One table?** One gate and one list of words, both from `LIVE_KEYS`. The keys themselves are still
  written twice, in `read_keys` and as text in the row; the unit test ties the two.
- **Page and table:** 11 rows of 11 and the notes agree, by script.
  `the_committed_pages_are_what_the_code_says` fails when they do not.
- **What the UI test compares:** the whole project as TOML, undo and redo, cue, mute, recorder phase,
  ambient scene, selection, windows and views, and the status line for letters. Not the song's place
  or the ambient voices. `Tab` and `Escape` are in part 1 to 4 only.
- **Counts once when held:** all but `Ctrl+S` and `Ctrl+Z`, which are no toggles, through `consume_press`
  (`B` through `heed`). Only a person at a keyboard makes an `R`, but for the two known ways.

### B

`blackout_key.rs` is byte for byte the base's. In `handle_shortcuts` nothing before `heed` returns, and
the game's keys taken before it hold no `B`. So B acts with a dialog, a sheet (put away live, just
before), a focused box or a running game.

### Every sound, under M and in Blackout

| Sound | M | Blackout |
|---|---|---|
| Songs, a cue's song (cues have no other sound) | silent, plays on; stopped where the mixer cannot open | **plays on** |
| Ambient scene, wall loops | silent at once / silent | fades / silent |
| Room and menu sounds, piece ticks and chimes, a pin's countdown | silent | silent |
| Built-in game, `/game/sound/place`, `sfx_at` | silent | silent |
| Controller aiming tone | silent | silent |
| Companion's voice | stopped within a frame | stopped |
| What a safety source's rule says | **heard** (fix 1) | silent (ADR 0015) |
| A safety source's one-shot sound | past the mute; a running show still has the room | silent |
| A song a safety source's rule starts with a cue | silent | plays |
| Test chime, speaker knock | silent (fix 3) | sounds, as before |
| A film's own sound track, the recorder | lumap plays none, and it makes none | the same |
| Other programs | not lumap's | not lumap's |

An alert's toast, flash, lamp and buzz do not ask the mute. A black wall with no game sounds and with
the show's music is what D3 wants. Every gate is worked out anew each frame, so lifting Blackout
brings back the ambient scene and the loops and nothing M holds; a chime or sentence that was cut off
does not come again.

The mute is one field of `Editor`: not in `Project`, so not in the file, the autosave, a cue or the undo
list. A show that starts again after a crash has its sound on.

### The changed tests

M's row, and Blackout with the music: D3 to the letter. E was missing from the list and acts. The page
test is unchanged. No other assertion was dropped: the old test's ramps moved to the mute's.

### Decided by the lead, 2026-12-22

- **Leaving a muted show stops its song** (`end_show_mute` in `music.rs`, called by `exit_show_mode` and,
  however show mode ended, by the next frame). The cues keep their place. A list that comes round and
  a scrub start no music either, until a GO, *Resume show* or *Play music* (`music_rests`). A song held
  by a pause stays held: it made no sound, and *Resume show* is somebody playing it. The laptop says once
  that the music has stopped.
- **A film taken under M keeps the music.** Said in `go-live.md` and beside *Mute sound* while filming.
- To-dos: `live-keys-act-with-the-projector-window-in-front`, `a-safety-alert-is-heard-in-quiet-hours`,
  `blackout-is-light-and-m-is-sound`.

What starts by itself outside a show (wall loops, a rule's sound, the companion) is heard again after a
muted show, as the decision is about the song. A rule or a schedule that GOes a cue starts its music.

### For the next reader: the safety alert under M

Not run. Look at exactly these:

- `state/quiet.rs`, `note_what_comes`: the lines from `if self.rules.quiet.safety && ...is_speaking()` to
  `self.rules.quiet.safety = ...`; then `safety_alert_acts` and `safety_alert_is_spoken`, whole.
- `state/rules.rs`, `dispatch_rule_event`: `note_what_comes(Some(&event))`, the loop over `fired`,
  `note_what_comes(None)`. The mark is right only if nothing leaves between the two.
- `state/music.rs`: `dark_or_muted`, `sync_music_mute` (the `alert` lines) and `end_show_mute`.
- The test: `the_shows_mute_silences_the_companion_but_never_a_safety_alert` in `quiet_tests.rs`.

Three ways it could be wrong:

1. **Too much is let through.** `alert_spoken` marks the voice, not a sentence. Chat that already sounds
   when the alert comes, or is queued behind it before the voice falls silent, is heard under M.
2. **Too little is.** `safety` is true only while the rules run. What they start later (a reply of the
   companion that comes some frames after, a cue's song, a sound played on a later frame) is muted. If
   `is_speaking()` is not yet true when `note_what_comes(None)` runs, the alert's sentence is cut too.
3. **Another gate silences it all the same**, or the source is not the marked one: Focus, the hush, quiet
   hours and Blackout still stop the voice in `companion_runtime.rs`, and an alert that comes by another
   road than a notification or an outside call (`names` is empty for every other event) is never marked.

### The merged text of `shortcuts.rs`, all three changes

This replaces the text near the top of this file. The first `k` must not be `mut` (`unused_mut`):

```rust
        if self.editor.show_mode {
            self.put_sheets_away(ctx);
        }
        // A sheet closes itself on Escape, as its Cancel does: the key is left for it.
        let sheet = self.sheet_open(ctx);
        if self.editor.show_mode {
            // Before every way out below: whatever is open, asked or focused, the wall can go
            // dark. `typing` is true of a focused button and a number box too.
            super::blackout_key::heed(ctx, &mut self.editor, now);
        }
        let k = ctx.input_mut(|i| read_keys(i, typing, game_active, sheet));
        let paste = ctx.input(|i| self.files.paste_keys.heard(i, now));
        let live = self.editor.show_mode;
        let mut k = if live { k.in_a_live_show() } else { k };
        // ... from `let modal_focus_key` to the end of `let restore_focus = ...;` unchanged
        if sheet {
            // Nothing behind a sheet answers a key: Delete, Space, R and M are for the sheet or
            // for nobody.
            return;
        }
        // An open menu or list is on top of everything else. `read_keys` took the key, so egui
        // never sees it and would leave the menu open. Only the Escape is used up: every other
        // key of the same frame, Blackout's first of all, still acts below.
        if k.escape && egui::Popup::is_any_open(ctx) {
            egui::Popup::close_all(ctx);
            k.escape = false;
        }
        if k.escape {
            // ... unchanged from here
```

### For the lane

```
cargo check -p lumap-session -p lumap-app --all-features --all-targets
cargo nextest run -p lumap-session --no-fail-fast -E 'test(/music_transport|quiet|room_audio/)'
WGPU_BACKEND=vulkan cargo nextest run -p lumap-app --all-features --no-fail-fast -E 'test(/live_keys|shortcuts::|record_key|blackout_key|live_safety|committed_pages/)'
cargo xtask docs
```

Added after the decisions: `a_film_of_a_muted_show...` in `record_tests.rs` (needs `record_tests` in the
second filter: add `|record_tests`), and three tests of a muted show's end in `music_transport_tests.rs`.

Most likely to fail to compile: `chords_of` in `flat_map` (`shortcuts.rs` tests); the `Arc::default()` of the
new test in `quiet_tests.rs`; the chained arrays in `ui_tests/show_tests/live_keys.rs`. Most likely to
fail when run: that `quiet_tests.rs` test, if the notification gate holds one of its three back.

## Last reading 2026-12-22

**STOP.** One fault in what `c9a14df5` added lets any program be heard under M. Read only: nothing was
built or run. No code was changed.

### Why it stops: a sentence queued with an alert is heard under M

- `alert_spoken` marks the voice and not a sentence. It lasts as long as `VoicePlayer::is_speaking()`
  (`quiet.rs`, `safety_alert_is_spoken`), which is also true while a line waits (`voice.rs`).
- Nothing asks the mute before a line is given to the voice: not `CompanionCommand::Say`,
  `speak_companion_fragment` or `speak_companion_filler` (`companion.rs`). So while an alert is said, a
  `/companion/say` from OSC, the phone, MCP or a rule waits behind it and is then spoken in full. A
  program that keeps one line waiting is heard for as long as it likes.
- `note_what_comes` marks whatever sounds when an alert's rules are done, also when they said nothing: a
  line given in the same frame just before the alert is heard too.
- Only the owner lists the safety sources, but the sender of a notification names itself
  (`/api/notify`, `/notify/<name>`). A program that knows a listed name can open this door itself.
- The test does not see it: it calls `voice.stop()` between the alert and the chat.

A way to mend it, not written: while M is on, give the voice only what is said while
`safety_alert_acts()`, at those three places. Test: chat right after an alert, with no `stop()` between,
and chat before it in the same frame; tick the voice and look at what the `FakeSpeaker` was asked to say.

### The author's three doubts

1. **Too much is let through: true**, as above. A song that an alert's rule starts with a cue does stay
   muted (`Jukebox::level` is 0), and so does a program's own `/game/sound/place`.
2. **Too little is: half true.** `say` marks the voice as speaking at once, so an alert's sentence is not
   cut by M. What a rule only sets going (a timer that rings later, the ambient scene) is muted.
3. **Another gate silences it: true, with or without M.** Focus, the hush, a hidden companion, *Never
   speaks*, Blackout, the voice switched off, and quiet hours when live with no show running. A source is
   known by its topic or the call's id, not by the call's display name.

### Can wait, from `d33a228d`

- **Playing from the song strip stays silent after a muted show whose cues still run.** `play_show_from`
  and `play_music_from` (`beat.rs`) go to `seek_show`, which starts no music while `music_rests`. Where
  they, or a party's first songs (`new_show/party.rs`), do start the music by themselves, `music_rests`
  stays set, so a list that comes round is silent. GO, *Resume show* and *Play music* clear it.
- **A projector plugged in during a muted party** (`party.rs` in the app) leaves the show and goes live
  again: the mute is lifted, the song stops, and the status line that says so is written over.

`music_rests` is in no file, autosave or undo step, and a newly opened show starts without it. Every way
out of a show goes through `exit_show_mode` or is seen to by the next frame. *Stop all* and a playlist
that moves on do not end the mute, which is meant. `music.rs` has 986 lines.

### Compiler and tests

Nothing found that would not compile. The merged text of `shortcuts.rs` above is right: the first `k`
without `mut`, the second with it, and both `Popup` calls are in egui 0.37.0. The tests of both commits can
fail. `the_shows_mute_silences_the_companion_but_never_a_safety_alert` goes in through
`dispatch_notification` but sees only `is_speaking()`: no line reaches its `FakeOut`.

## The mend after the last reading 2026-12-22

Written by reading. Nothing was built and no test was run; only `rustfmt` and `todo.py check` were.
The fault was as the last reading says: each line it names was read again first. Where this section and
an older one above disagree, this one is right (`safety_alert_is_spoken` and `alert_spoken` are gone).

### What changed

- `crates/lumap-session/src/state/spoken.rs` (new): `CompanionVoice` keeps the player private, and
  `Editor::speak_line` (77) is the one door to it. `keep_the_voice_to_the_mute` (96) takes back what was
  given before `M`.
- `crates/lumap-sources/src/voice.rs`: `SpokenLine` (154) carries `alert` with the words, through the wait,
  the making, a second try and the sound; `give` (339) replaces `say_stream`; `keep_only_alerts` (367) cuts
  the rest.
- `state/companion.rs` 326, 337 and 788: the three callers. A refused `Say` still writes its bubble,
  which is not marked as spoken.
- `state/music.rs` 543: `sync_music_mute` calls `keep_the_voice_to_the_mute`. It runs inside
  `toggle_show_mute`, so the cut is in the frame of the press, and in every `tick_cues`.
- `state/quiet.rs`: `alert_spoken` and `safety_alert_is_spoken` deleted.
- The changelog, `docs/perform/go-live.md`, three new to-dos and the body of
  `a-safety-alert-is-heard-in-quiet-hours`.

### The one place the mute is asked

`Editor::speak_line`. `player` is a private field of `CompanionVoice`, which has no way to say a line, so a
caller in any other file that passes the door by does not compile. The mark is not an argument:
`speak_line` reads `safety_alert_acts()`, true only between the two `note_what_comes` of
`dispatch_rule_event`, for a notification or an incoming call from a listed source. A refused line is
dropped, and the log says so once a mute, without the words.

The base had no log line for refused speech. The nearest is `refused {address}: {why}` in
`game_switch.rs`; the new line has its form and its level (debug).

### Every caller, and how it arrives

| Who asks | By | Then |
|---|---|---|
| `/companion/say` from OSC, MIDI or a rule | `companion_osc_control` | `Say` |
| A program or a phone, `/api/companion/say` | `lumap-control/src/web/companion.rs` | `Say` |
| MCP | `lumap-control/src/mcp.rs` | `Say` |
| The lab | `editor/lab/act.rs` | `Say` |
| The speech bubble box | `panels/steps/companion_ui.rs` | `Say` |
| The Co-Pilot's whole answer, and why a hand-over failed | `editor/copilot.rs` | `Say` |
| The companion's own replies, "say ..." | `companion_tell.rs` (two) | `Say` |
| Speaking first | `notify.rs`, `companion_speak_first` | `Say` |
| The Co-Pilot's answer as it streams, and its tail | `editor/copilot.rs` (two) | `speak_companion_fragment` |
| "One moment" while it thinks | `companion_runtime.rs` | `speak_companion_filler` |

`Say` and the two functions call `speak_line`; nothing else does. No game speaks. The other calls on
`companion.voice` stop it, place it, tick it, warm it up or look at it.

### Tests, and why each fails without the mend

In `quiet_tests.rs`. They go in through `dispatch_notification` and `/companion/say`, tick the companion,
and compare the sentences that reached the `FakeOut`. No test calls `voice.stop()`. On `c9a14df5`:

- `under_the_shows_mute_only_a_safety_alerts_own_words_reach_the_speakers` (a, b): fails. "Just before" is
  given to the voice and sounds first, and what is asked after the alert waits and is said. That the
  alert is heard at all (a) held there too.
- `pressing_mute_cuts_what_is_said_and_keeps_the_alert_that_waits` (c): fails. The voice is marked, so the
  press cuts nothing.
- `pressing_mute_drops_the_line_that_waits_behind_an_alert_and_lets_the_alert_finish` (c): fails.
  "Waiting" is said after the alert.
- `what_was_asked_for_under_the_mute_is_not_said_when_it_is_lifted` (d): fails. The line waited behind the
  alert and is said.
- `with_the_sound_on_the_companion_says_one_line_after_the_other_as_before` (e): **passes there too**. It is
  a guard on the queue, which was rewritten.

`keeping_only_alerts_cuts_any_other_line_and_a_joined_piece_is_no_alert` in `voice_tests.rs` needs the new
functions. `the_shows_mute_silences_the_companion_but_never_a_safety_alert` is replaced by the first.

### For the lane

```
cargo check -p lumap-sources -p lumap-session -p lumap-app --all-features --all-targets
cargo nextest run -p lumap-sources --no-fail-fast -E 'test(/voice|companion/)'
cargo nextest run -p lumap-session --no-fail-fast -E 'test(/quiet|companion|music_transport|notify/)'
cargo xtask docs
```

and then the commands of the second reading, unchanged.

### Least sure of

1. **The timing in the tests**: five frames of 0.2 s to a sentence of 0.5 s, and `tick_companion` with no
   other gate shut. `SpokenShow::new` asserts that no gate is, so a failure there is the test's set-up.
2. **An alert can still be lost, by ways that were there before.** An empty `/companion/say` stops the
   voice, an alert's line too, under `M` as without it: a program can cut an alert short but not be heard.
   With the sound on, the one waiting place goes to the newest line, so chat can take an alert's.
3. **A sound that is not speech.** `dark_or_muted` still lets a sound past `M` while an alert's rules run,
   such as a rule's `/game/sound/place`. That is the second reading's choice, it was not asked about, and
   D3 with the one exception for words would have it silent. The lead should say.

Who may set off an alert at all is the to-do `a-safety-source-proves-who-it-is`: until then a program that
sends under a listed name has the owner's rule speak under `M`. It chooses when, not the rule's words.

### For the last reader

- `state/spoken.rs`, whole (103 lines): is there a way to `player` but `speak_line`?
- `voice.rs`: `give` 339 to 363, `keep_only_alerts` 367 to 382, `dispatch` 410 to 421, and in `tick` the
  loop over `poll_ready` and the `waiting.take()`: does the mark go with the line at each step?
- `state/quiet.rs`: `note_what_comes` 465 and `safety_alert_acts` 486; `state/rules.rs`,
  `dispatch_rule_event`: does anything leave between the two marks?
- `state/companion.rs` 785 to 795: `speak_line` is now called before the bubble is made.
- `state/quiet_tests.rs` from 459 to the end.

## Last reading of the mend 2026-12-22

**READY for the lane.** Read only: nothing was built or run but `rustfmt --check` and `todo.py check`. The
fault of the last reading is closed: under M a line is heard only if it was asked for while an alert's own
rules ran. One comment was changed (`spoken.rs`: a source is known by the name its sender gives).

### One place

- `player` is private to `state/spoken.rs`. That file has three `impl`s (`From<VoicePlayer>`,
  `CompanionVoice`, `Editor`); none returns the player or its queue, and only `speak_line` calls `give`.
- One player is made in the product, in `CompanionRuntime::default` (`companion.rs` 131 to 133). The others
  are in tests. `From<VoicePlayer>` and the `voice` field are public, so code could put in a player that was
  already given a line. Nothing does.
- Speech is made only by the `Speaker` inside that player: `windows_speech_command` and
  `posix_speech_commands` (`live_input/os.rs`) have no other caller. They write a WAV file, which the player
  plays. No page of the phone speaks, no game does, and there is no button that tries the voice.
- **Speech paths that do not meet the mute: none.** `Say`, `speak_companion_fragment` and
  `speak_companion_filler` meet it in `speak_line`. In the table of callers above, `companion_speak_first`
  has no caller in the product yet, only tests.

### The mark is a scope

- `safety_alert_acts()` reads a flag that `dispatch_rule_event` (`rules.rs` 312 to 318) sets before the loop
  over the fired rules and clears after it, on one thread, with no way out between. No time is involved.
- A rule event inside it returns at once (`dispatching`, before the flag is touched). The queues of the
  phone and MIDI are drained elsewhere, not by a rule's action.
- The words are the rule's own: `RuleAction::Param` sends the text typed into the rule. The sender of a
  notification chooses when, not what. Who may send one is `a-safety-source-proves-who-it-is`, with a note.
- `dark_or_muted` (`music.rs` 529) asks the same flag, so an alert's own sound passes M in the same scope and
  not in a window. The lead decided that it may. What asks once a frame (ambient, loops) asks outside it.

### Dropped for good

- A refused line returns before `give` and is stored nowhere. What M cuts is set to `None`; the helper's late
  answer has another number and its file is deleted. Neither can come out later. A Co-Pilot answer that is
  still coming when M is lifted is heard from there on: those are new pieces, not the refused ones.
- The cut is real: the system's voice only writes a file, and lumap plays it. Letting the clip go stops the
  mixer's voice, or ends `ffplay`, from the clip's own thread. The Windows helper may work on to the end of
  its file, in silence. There is no limit to write in the guide.

### The tests

By reading `c9a14df5`, the four fail there as the mend says, the first already at the bubble that says it is
spoken; (e) passes there and is a guard. The timing holds: a sentence starts in the first frame after it is
asked for, or in the second after the one before it ends, and lasts three frames of 0.2 s. The fake answers
in the next tick, so no count of frames depends on the machine.

### Can wait

1. **A program can silence an alert** (older than the mend, confirmed): an empty `/companion/say` stops it,
   and with the sound on a newer line takes its waiting place. New to-do, priority 1:
   `a-safety-alert-is-never-cut-short`. A refused line also takes the alert's place in the bubble.
2. **Clippy may refuse `VoicePlayer::give`** (`needless_pass_by_value`): `SpokenLine { text, ..line }` only
   copies the two flags, so `line` is never moved. It compiles; not changed, as it is not certain. If it
   fires, take `mut line`, trim into `line.text`, and drop the second `let line`.

### For whoever merges this with the wall held black after a restart

These gates decide sound under Blackout in this branch. Each reads `project.blackout`, which the other
branch keeps on every frame while the wall is held; add `wall_held_black()` where it must not depend on that.

| Sound | Gate |
|---|---|
| Companion, when asked | `state/companion.rs` 323 (piece), 334 (filler), 786 (`Say`) |
| Companion, each frame | `state/companion_runtime.rs` 64 |
| Room, menu, loops | `dark_or_muted`, `state/music.rs` 530, by `state/room_audio.rs` 444 |
| `/game/sound/place`, `sfx_at` | the same, by `state/game_dev.rs` 475 |
| Built-in game | `crates/lumap-app/src/editor/shortcuts.rs` 242 |
| Ambient scene | `state/ambient.rs` 427 |
| Songs | none: `sync_music_mute`, `state/music.rs` 537, asks M alone |
| Test chime, grab sound tried | none: `state/room_audio.rs` 548 and 562 ask M alone |

`sync_music_mute` will conflict. The songs must be muted for `show_is_muted() || wall_held_black()`, without
`project.blackout` (D3), and `end_show_mute` and `keep_the_voice_to_the_mute` must stay in it. A held wall must
be asked there by itself: nothing else keeps the songs silent.
