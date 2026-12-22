# Game Mode follows hands by itself

Written 2026-12-22, not built or run.

**Build it and have a second agent read it before it lands: it is about hands in a live show.** With
Game Mode on and its box ticked, hands are now followed and sent to the game, live too. A hand that is
followed *only* for the game is kept from everything else in lumap: the hand cursor (menus, grabbing,
presence), signs (Camera learn, automations, Blackout), the companion and the fist that wipes paint.
What to read first: `only_sent` in `watching.rs`, and `for_the_show`, `for_the_game`,
`only_for_a_game` and `hand_cursor` in `live_hands.rs`. Blackout itself is not touched.

## Files changed

- `crates/lumap-session/src/state/game_input.rs`: `Editor::game_hears_hands`.
- `crates/lumap-app/src/editor/watching.rs`: the new reason to follow hands.
- `crates/lumap-app/src/editor/live_hands.rs`: hands followed only for a game reach nothing else.
- `crates/lumap-app/src/editor/panels/steps/game.rs`, `game_dev_ui.rs`: the line under the box.
- `crates/lumap-app/src/editor/ui_tests/mod.rs`: one `mod` line.
- `docs/developers/game-kit.md`, `docs/developers/touchdesigner.md` (its workaround is gone). The site
  pages have to be made again with `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-session a_game_of_ones_own_hears_hands`:
  `a_game_of_ones_own_hears_hands_while_they_can_be_sent_to_it`.
- `cargo nextest run -p lumap-app game_hands_tests` (new file, through `LumapApp::frame`):
  `game_mode_alone_sends_the_game_a_hand_until_its_box_is_unticked`,
  `the_game_card_says_why_no_hand_is_followed_and_mends_it`.
- `cargo nextest run -p lumap-app only_for_a_game`:
  `a_hand_followed_only_for_a_game_does_nothing_in_a_live_show`,
  `a_fist_followed_only_for_a_game_wipes_no_paint`.

The hand itself is put in the worker's report, and only when the worker was asked for hands: no hand
model runs in these tests. Run the neighbours too: `cargo nextest run -p lumap-app hand game watching
camera_use live_tests`.

## To check by hand in the app

Interactive, *For game developers*: tick the Spout box with a webcam in place. *Following hands.* shows
under *Send what the camera sees to the game (OSC)*, and *OSC monitor* lists `/lumap/hand/0`. Turn the
camera off, turn *Follow hands* off, and take the camera away: each line has its button.

## To check on the real rig

- A game in Unity, Godot or TouchDesigner gets the hand, before and after going live.
- Live, with Game Mode alone: pinches and fists change nothing on the wall but the game.
- *Set the camera for quick hands* now also takes shorter pictures for a game: whether zones and the
  torch still read well in the darker picture.

## Least sure of

- That the fake camera, which sends no picture, stays watched long enough in the frame tests. The same
  is done in `live_hands_tests.rs`, but without the whole frame.
- Labels are looked for by part of their words: a second match would make the test panic.
- With a desk camera that draws, the line tells of the hand at the desk, while the game is sent the
  hands at the wall.
- When the show's camera was moved and a second one took over, the hand from that second camera no
  longer reaches the wall while only a game follows hands. It is not sent to the game either, as before.

## Left on the to-do

- Unticking the box, or switching Game Mode off, sends no last "gone": the game keeps the last hand it
  was sent. That was so before.
- No line shows when the port is 0 or the address waits for a yes; other notices say those.

## Changelog line

A game on Game Mode now gets the hands the camera sees without anything else switched on.

## Second reading

2026-12-22, by an agent that did not write it. Read against the source; nothing built or run but
`rustfmt --check` and `todo.py check`.

### Fixed: a hand followed only for a game could paint on the wall

The writer's list of what is kept away missed the pen. `Runtime::sync` (`lumap-session/src/room.rs`)
gives a *Paint with your hand* source the desk camera's report when that camera runs, and otherwise the
wall camera's report as it is, with no gate. With a drawing camera named in the show but not running
(unplugged, lent, failed), the wall's camera was not asked for hands before. With Game Mode it now is,
so a pinch in front of it would have drawn, live too. The flag moved from `HandsAtWork` to
`Editor::hands.only_sent`, beside `trying`, and `sync` hands such paint no report while it is set.
New test: `cargo nextest run -p lumap-session paint_never_follows_hands`
(`paint_never_follows_hands_that_are_only_sent_to_a_game`).

### Who hears of a hand

"Only for a game" is a hand followed because `game_hears_hands` and nothing else asked.

| Consumer | How it hears | A hand only for a game reaches it? |
|---|---|---|
| Menus on the wall, grabbing in the room, snow dome, ring on the projector | `Editor::hand_cursor` | No: `hand_cursor` returns first |
| Corners moved by a pinch | `move_corner`, from `hand_cursor` | No, and one that is held is let go |
| Room presence, night mode's "someone moves" | `Editor::hand_cursor` | No. It did not before either, but for the backup camera (below) |
| Blackout, faders and anything else by Camera learn | `signs`, then `camera_events` | No: `for_the_show` |
| Automations, `/record/*` by a sign (D2) | `dispatch_camera_rules`, `send_camera_patches` | No: same gate; asking for signs at all makes hands *used* |
| Teaching a sign | `cam_learn` | Teaching makes hands *used* |
| Fist that wipes paint | `hold_fist` | No: `for_the_show` |
| Paint by hand | `HandPen::draw`, `pen_position` | **It did, without a running desk camera. Fixed** |
| Companion: following, face dimming, the open hand that hushes it | `tick_companion` | No: `for_the_show` in `live.rs` |
| Built-in games | `camera_points` | Never at once: `game_hears_hands` is false then |
| Room effects from shadows, zones, torch, beam dimming | shadows, motion, spot, `BeamWatch` | They read no hands |
| Camera card, Try your hands, hand marks on the editor's own picture | `panels.seen` | Yes, shown only; not on a projector |
| Camera set for quick hands | `HandShutter` | Yes, meant (below) |
| Phone remote, OSC feedback, lab, assistant, recorder | none reads the report's hands | No |
| The game | `for_the_game`, `/lumap/hand/*`, `/lumap/stage/hand/*` | Yes: the purpose |

### Presence and light off people

- Game Mode off, box unticked, or anything else following hands: `only_sent` is false and every changed
  expression gives what it gave before.
- Beam dimming has its own cameras and worker and never used hands.
- One signal is lost with Game Mode on: live, after the main camera was moved, the backup camera's hand
  reached `hand_cursor` though nothing asked for hands, and so counted as somebody in the room. It
  also moved menus. It is now kept away. Movement still counts, and what is lost can only let the room
  go to rest sooner; it lights nobody.

### Where hands can go

- `game.enabled`, `osc_host`, `osc_port` and `stream_vision` (ticked by default) are in the show file.
  A stranger's show can therefore switch this on, and OSC or a program can set `/game/enabled`,
  `/game/osc_port` and `/game/stream_vision`. None of them can set `osc_host`.
- Off this computer nothing goes before a person presses Allow for that very host and port
  (`game_messages_may_go`, asked again at each send). The yes is kept in this computer's
  `this-computer.toml`, not in the show; a phone and the lab are refused the button.
- To this computer (`127.0.0.1`, `localhost`, `::1`) no yes is asked. A show from somebody else with
  Game Mode on now makes the camera look for hands, live too, and any program here can listen.
  The camera itself already came on for such a show.

### Blackout and the picture

`git diff` touches no Blackout code. Hands go on being sent during a Blackout. The game's path draws
nothing. UDP is sent on the frame's thread as before; the hand model runs on the camera's worker.

### The camera set for quick hands

It is on by default, so **Game Mode alone now sets the show camera's exposure while a hand is in view**,
in a live show too. A camera that dims beams is left alone (`User::Beam`), as are scans, films and a
camera shown on the wall. Presence, zones, shadows and the torch share the camera and are not in that
list, as before with any other use of hands. Motion is measured on evened brightness, and a picture too
dark to judge pauses presence and does not say "empty". So no miss in a beam was found. Not proved: that
zones do not jump while the exposure is searched for (a second or two), and that the companion's
face dimming, which reads shadows and movement, is as good in the shorter picture. Try both on the rig.

### Merging with the crew's other branches

- `blackout-held-by-a-sign-...`: one field in `HandsAtWork`, no overlap; merges by itself.
- `hands-off-switch-while-live`: **conflicts** in `live_hands.rs` (`for_the_show`, `hand_cursor`) and in
  the tests' last lines. Keep both: `for_the_game` must drop hands, `depth.hands` too, when
  `!hands_on()` or `trying`; `hand_cursor` returns on `!hands_on() || only_for_a_game(seen) ||
  !allow_hand_cursor(seen)`. `editor.hands.off` is gone there: `game_dev_ui::hands_state` and
  `game_hands_tests.rs` use it and will not compile until they use `hands_on()` and `toggle_hands`. Git
  does not report those two.
- `camera-a-second-camera-takes-over-softly`: merges by itself, but its `at_the_wall = hands` would then
  start the second camera for a game, which never gets that camera's hands. Make it `used && !off`.

### Tests

The two in `game_hands_tests.rs` drive `LumapApp::frame`; the ones in `live_hands_tests.rs` drive
`tick_vision`, not a frame. The listener binds port 0 on the loopback, does not block, and waits up to
20 s; sending is on the test's own thread. A stepped fake camera publishes no picture until stepped,
so the worker never overwrites the test's hand. `Following hands.` and `The camera is off` are each in
one place in the app's source. `FOLLOW` and `TURN_ON` have one other place each, closed in these tests.

### For the lane

- `docs/ordinary-names.txt` (held): one line, `Following hands`, after `Following`. *Choose a camera in
  Rig* holds the term Rig and needs none. Then `cargo xtask docs`.
- `room.rs` is now 999 lines of 1000.
- Files held by others are untouched.

Verdict: ready for the lane, with doubts (dangerous kind: build and test before it lands; the exposure in a live show and the merge with hands-off-switch-while-live)

## Third reading (the lead, who wrote none of it; no behaviour added)

Read `5c7d0138` line by line, because the second reader had to write behaviour here.

- `Hands::only_sent` is set every frame in `watching.rs` as `!off && !used && game_hears_hands()`.
  Paint by hand with no drawing camera named makes `used` true, so `only_sent` is false there
  and paint keeps the wall camera's hand as before.
- The new arm in `Runtime::sync` (`None if by_hand && editor.hands.only_sent => None`) is
  reached only when a drawing camera is named and is not running: the one case where the wall
  camera's hand reached the paint without anything in the show having asked for hands.
- `Hands` derives `Default`, so the new field needs no other line. `room.rs` stands at 999
  lines: nothing else landing may add to it.

Verdict: ready for the lane, with doubts (the merge with the hands-off switch, which removes
`hands.off`; the camera's exposure changing live)

## Independent last reading

Read 2026-12-22 by someone who wrote none of it. No code changed, nothing built or run except rustfmt
and `todo.py check` (both clean). No fault in behaviour found.

- **Order.** In `live.rs` one function calls `tick_vision`, then `set_desk`, then `room.sync`, with no
  way out between them. `tick_vision` always goes through `asked`, which sets `only_sent` every frame, so
  `sync` reads this frame's value.
- **False when the show uses hands.** `only_sent` needs `!used`, and `used` holds paint without a drawing
  camera, trying, Hands on the map, mapped signs, teaching, automations that need hands, a built-in game
  and a companion that follows. The one use left out on purpose is paint at a drawing camera of its own:
  its worker is `self.desk`, and the arm above the new one gives it that report whatever `only_sent` is.
- **The arm.** Reached only for paint by hand, with no drawing worker running. Rooms, light and
  controller paint fall through to the wall camera as before. `match` stays exhaustive.
- **Every reader of the wall camera's hands**, by grep in `lumap-session` and `lumap-app`:
  `HandPen::draw` and `pen_position` (behind `Inputs::vision`: the arm); `signs`, so Camera learn
  and automations (`for_the_show`); `hold_fist` (`for_the_show`); the companion's hand
  position and open-palm hush (`for_the_show` in `live.rs`); `hand_cursor`, so menus, grab, corners, snow
  dome and presence (`only_for_a_game`, the backup camera's hand too). The rest only shows or measures:
  `tell_of_the_hand`, hand marks, the numbers, the exposure. `stream_game_vision` is the purpose.
- **The test** fails without the arm: `ink` would be handed the wall's report and
  `vision.is_none()` would not hold. It sets `only_sent` by hand; no test drives a whole frame with Game
  Mode, hand paint and a drawing camera that does not run. The order above is held by reading only.
- `room.rs` is 999 lines, inside the limit of 1000.

For the lane: `cargo nextest run -p lumap-session paint_never_follows_hands a_game_of_ones_own_hears_hands`
and `cargo nextest run -p lumap-app live_hands game_hands watching`.

Verdict: ready for the lane, with doubts (built and tested before it lands; the merge with hands-off-switch-while-live as the second reading says; the exposure changing in a live show)
