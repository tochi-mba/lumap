# Blackout held by a hand sign ends when it is let go, while something is taught too

Written 2026-12-22. Not built, not run. **This is Blackout: build it, run its tests and have it read
by a second agent before it lands.**

The finding was true. While something was taught, `camera_events` kept the new readings as the
previous ones and returned before anything was sent. A sign let go then was already "off" when the
teaching ended, so the switch never saw it change and the wall stayed dark.

Now, while something is taught, only a switch going off is sent, and only for a sign or a zone that
the show had heard come on. One that begins during the teaching is kept in `HandsAtWork::unheard`
until it is let go, and letting it go turns no switch off, during the teaching or after it. Before,
one let go after the teaching ended a Blackout that somebody had pressed. Nothing new can turn a
switch on.

## Files changed

- `crates/lumap-app/src/editor/live_camera.rs`: `camera_events`, `let_go`, and the new
  `camera_patches` and `remember`
- `crates/lumap-app/src/editor/live_hands.rs`: the field `HandsAtWork::unheard`
- `crates/lumap-app/src/editor/panels/steps/camera_learn.rs`: its first comment only
- `crates/lumap-app/src/editor/ui_tests/camera_learn_tests.rs`
- `docs/interactive/zones-and-gestures.md` (run `cargo xtask docs`: its HTML is not made)

`camlearn.rs` needed no change, and no line is needed in a held file.

## Tests written

`cargo nextest run -p lumap-app camera_learn_tests`

- `a_blackout_held_by_a_sign_ends_when_it_is_let_go_while_teaching`: fails without the change
- `a_sign_made_only_while_teaching_never_ends_a_blackout_somebody_pressed`: fails without the change
  where the sign is let go after the teaching, and where the camera stops
- `b_ends_a_blackout_a_sign_still_holds_while_teaching`: a guard, which should pass without the
  change too

Beside them: `cargo nextest run -p lumap-app live_tests live_hands live_camera watching hand_tests camera_tests`

## To check by hand in the app

- Tie *Open hand* to Blackout as a switch. Hold it, press *Learn as button*, let the sign go
  while it teaches: the wall comes back.
- Press B while it teaches, make and drop the sign: the wall stays dark until B.

## To check on the real rig

- The same with a late camera, and with the sign dropped just as *Learn as button* is pressed.

## Least sure of

- Nothing was compiled. The tests feed `camera_events`, which the app calls for every fresh report
  of the camera; no worker runs in them.
- Every switch a sign or a zone held goes off this way, not Blackout alone.
- What counts as let go is what counts when nothing is taught: also switching hands off, opening
  *Try your hands* and a camera that stops.
- A sign tied to Blackout and still made as the teaching ends does nothing until it is made anew.

## Left on the to-do

- Building, running and the second reading.
- Blackout learned as a fader is not mended: it is on at any reading above nothing, taught or not.
  Faders do not move while something is taught, so that no teaching turns the brightness down.
- As before, and not only while teaching: a sign that the show heard ends a Blackout when it is let
  go even if somebody pressed B off and on again meanwhile.

## Changelog line

A Blackout held by a hand sign now ends when the sign is let go while Camera learn is teaching, and
a sign made only for the teaching never ends a Blackout you pressed.
