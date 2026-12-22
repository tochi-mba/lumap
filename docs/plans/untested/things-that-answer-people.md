# Things that answer people: Camera learn asks before it ties

Written 2026-12-22. Not built, not run. The card of the to-do is not in this change; only its
fault in learning is.

Before: Camera learn tied the first zone or sign that read over a half, zones first. Now it asks
whether you teach a sign or a zone, waits three seconds of pictures, counts three times, and ties
what you say yes to.

## Files changed

- `crates/lumap-core/src/camlearn.rs` (new), `crates/lumap-core/src/lib.rs`
- `crates/lumap-session/src/state/mod.rs`: `Editor::cam_learn` is an `Option<CamLearn>`, no longer
  an address and a mode
- `crates/lumap-app/src/editor/live_camera.rs`: `camera_events` counts while something is taught,
  and going live ends it
- `crates/lumap-app/src/editor/live_hands.rs`: `HandsAtWork::picture` is `pub(super)`
- `crates/lumap-app/src/editor/panels/steps/camera_learn.rs` (new), `steps/mod.rs`,
  `steps/watch.rs` (its learn buttons and row moved out; *Record on or off* is no longer offered)
- `crates/lumap-app/src/editor/panels/param_menu.rs`
- Tests: `editor/live_tests.rs`, `editor/ui_tests/camera_learn_tests.rs` (new), `ui_tests/mod.rs`,
  `ui_tests/param_menu_tests.rs` (follows the new type)
- `docs/interactive/zones-and-gestures.md`, `docs/developers/touchdesigner.md`
- `todo/things-that-answer-people.md` rewritten to what is left; new
  `todo/teach-it-counts-false-alarms.md` and `todo/signs-are-held-and-say-why-not.md`

## Tests written

`cargo nextest run -p lumap-core camlearn`

- `a_zone_that_moves_by_itself_is_never_learned_as_a_sign`
- `nothing_counts_while_somebody_gets_ready`
- `it_asks_after_three_times_and_offers_what_else_it_saw`
- `only_what_can_start_a_recording_is_kept_from_the_camera`

`cargo nextest run -p lumap-app camera_learn_tests`

- `a_sign_is_learned_after_a_yes_and_never_the_zone_that_moves_by_itself`
- `it_can_be_the_other_one_or_done_again_or_cancelled`
- `a_zone_is_taught_with_the_keyboard_alone`
- `the_camera_is_not_taught_to_start_a_recording`

`cargo nextest run -p lumap-app a_live_show_answers_people_and_teaches_nothing`

Changed: `cargo nextest run -p lumap-app a_faders_menu_arms_camera_learn_and_clears_its_zones`

Worth running beside them, as they go through `camera_events` or the card:
`cargo nextest run -p lumap-app live_tests live_hands camera_tests hand_tests disabled_reason every_control a11y`

## To check by hand in the app

- Perform, *Control*, *Camera* card, a show with a zone: *Learn as button*, *A hand sign*, the
  countdown, the count, *Yes, Open hand*, then Undo.
- The same in a show with no zone: it goes straight to *Get ready*.
- Right-click Master, *Camera Learn (zone / gesture)*: the status names the Camera card and the
  teaching is there.
- A narrow window: the answers wrap and nothing scrolls sideways.

## To check on the real rig

- A zone drawn over the moving picture on the wall, and a sign taught in front of it: only signs
  are offered.
- Whether three seconds are enough to get from the mouse to where the camera sees the hand, and
  with a camera that is 1.6 s late whether the count feels right.
- A camera with fewer than four pictures a second makes the countdown longer (one picture adds at
  most 0.25 s, as in `Held`).

## Least sure of

- Nothing was compiled. Names and signatures were read in the source, egui's and egui_kittest's
  only through how neighbouring code uses them.
- `a_zone_is_taught_with_the_keyboard_alone`: that `focus()` then Enter presses an egui button in
  the harness was not seen in a test here (Space is GO in this workspace, so it is not used).
- The UI tests hold the camera off (`set_camera_busy(None, true)`) so that no worker's report
  comes between the ones they tell. Read in `watch_wall` and `stop_watching`, not run.
- The first UI test expects `/cue/go` with one stored cue to make `cues.current` `Some(0)` at once.
- `presses.tick` now runs while something is taught, so a sign held at the end is not pressed anew.
  A switch that was held on when teaching began still keeps its state until the next flip, as before.

## Left on the to-do

- The card itself, and a window for the teaching started from a right-click menu. That needs a line
  in `crates/lumap-app/src/editor/frame.rs` (first crew), beside `panels::steps::try_hand::window`.
- `docs/ordinary-names.txt` (first crew) may need these new names on screen, under "says what it
  does where it stands": `A hand sign`, `Do it again`, `Moving in a zone`.
- Left because it is never written first: the hold of 1.5 s and 0.8 s (it decides when a sign turns
  Blackout on or presses GO), and a `hold` field in `CamMapping` (the show file's format).
- A tie or an automation that already starts a recording from the camera still does; only teaching a
  new one is refused. Switching the old ones off is `hands-off-switch-while-live`.

## Changelog line

Camera learn no longer takes the first thing that moves: say whether it is a hand sign or a zone, do
it three times, and nothing is tied to it until you say yes.
