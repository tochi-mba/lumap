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

## Second reading

Read 2026-12-22 against `8f95c5cd`, by an agent that did not write it. Nothing was built or run. No
code was changed. **This is Blackout: it must be built and tested before it lands.**

"Heard" is a sign or a zone that came on while nothing was taught. "Before" is the old code. The
sign is tied to Blackout as a switch, and a zone goes the same way unless its row says otherwise.

| # | What happens | Sent now | Blackout at the end | Right? |
|---|---|---|---|---|
| 1 | Heard, let go before the teaching | on, off | off | yes, as before |
| 2 | Heard, let go while teaching, or in the first report after *Learn* | on, off | off | yes; before it stuck |
| 3 | Heard, held through the teaching (ended, cancelled or gone live), then let go | on, off | off | yes, as before |
| 4 | Made and let go while teaching | nothing | as it was | yes |
| 5 | Made while teaching, let go after it | nothing | as it was | yes; before it ended a pressed one |
| 6 | Made while teaching, camera stops or hands go off, teaching or after | nothing | as it was | yes; before it ended a pressed one |
| 7 | Heard, let go while teaching, made again, let go in or after the teaching | on, off | off | yes, never on by itself |
| 8 | Heard; camera stops, hands go off or *Try your hands* opens while teaching | on, off | off | as when nothing is taught; before, a camera that stopped did this and the other two stuck |
| 9 | Heard, B off while teaching, hand still up, then let go | on, off | off | yes, B ends it |
| 10 | Nothing made, or row 4, 5 or 6, with B pressed on at any point | nothing | on until B | yes |
| 11 | **B on, then heard, then let go while teaching** | on, off | **off** | **NO. A person pressed it and did not press again. Before, it stayed on** |
| 12 | **Heard, B off and on again (before or while teaching), then let go while teaching** | on, off | **off** | **NO, the same. Before, it stayed on** |
| 13 | Rows 11 and 12 with row 8 in place of letting go | on, off | **off** | **NO.** The camera stopping did this before; the other two are new |
| 14 | Rows 11 and 12 with nothing taught, or let go after the teaching | on, off | **off** | **NO**, an old fault |
| 15 | Two signs heard, one let go while the other is made | on, on, off | **off** | **NO**, old, and new while teaching |
| 16 | One heard, a second made while teaching, the first let go | on, off | off | yes, the second held nothing |
| 17 | A zone reading that dips from 0.5 to 0.45 while teaching, and rises again | on, off | off, and stays off | doubtful: a press ends only at 0.35, and before it stayed on |
| 18 | Hand up, B off or row 5, camera stops and comes back with the hand still up, nothing taught | on | **on** | **NO new sign was made**; an old fault |

- **Why it goes back.** Rows 11 to 13 are ones this change adds: the old code swallowed the "off"
  there, and the wall stayed dark as the person asked. `unheard` knows who heard the sign, not who
  turned Blackout on.
- **What would mend it.** Remember which keys hold the Blackout. One joins when its "on" turns
  Blackout on, or while others hold it. All are forgotten when Blackout is seen off. "Off" is sent
  for `/show/blackout` only when the last of them is let go. A press off and on between two camera
  reports needs a count of presses, not only the value. That is new behaviour outside the teaching
  too, so it was not written here: it needs its own reading.
- **`unheard`** cannot grow without end or go stale. `remember` drops every key that is not at 0.5
  or more in the report just taken, and adds one only when it was not on in the report before, so
  each is there once. `let_go` sends zeros and so empties it, and `stop_watching` calls that first.
  Loading a show leaves it until that sign is let go, which is right: the new show never heard it.
  It holds back only "off", so it can swallow no press.
- **Fader.** A fault, and two clicks away: the Camera card lists Blackout beside *Learn as fader*.
  Any reading but 0 is on, so noise blacks the wall by itself, a last step of 1/256 or less is not
  sent, and while something is taught nothing is. This change makes it neither better nor worse.
- **To-dos added:** `blackout-a-person-pressed-is-never-ended-by-a-sign` (1; rows 11 to 15, 17, 18),
  `blackout-taught-as-a-fader-sticks-or-comes-on-by-itself` (1),
  `letting-go-of-a-sign-stops-no-cue-and-wipes-no-paint` (2).
- **Other switches that now go off while teaching.** Any address can be tied. Harmless or wanted:
  `/ambient/on`, `/ambient/hold`, `/ambient/override`, `/ambient/grab`, `/ambient/focus`,
  `/ambient/path_light`, `/game/enabled`, `/music/outside`, a surface's `visible`, a projector's
  `enabled` and `linear_light`, a film's `play` and `loop`. "Off" does nothing for GO, Back, Pause,
  Resume, a moment, `/record/start`, `stop` and `toggle`, and *Friends are here*. "Off" does harm for:
  - `/ambient/quiet` and `/ambient/night`: brings light back to a room that sleeps;
  - `/cue/stop` and `/paint/<id>/clear`: does the thing again, on what somebody started since;
  - `/record/active`: ends a recording. The card refuses to teach it, but a show file may hold it.

  All of them do the same when nothing is taught. Sending only `/show/blackout` while teaching would
  be the smaller change, and would keep "nothing in the show happens" true for the rest.
- **Tests.** They press the real card and the real B key and call `camera_events` and `let_go`
  directly. By hand: the first fails on the old code at "let go, and the wall stayed dark", the
  second at "let go after it was taught", the third passes on both, as its writer says. No existing
  test was edited. None covers rows 11 to 13, 15 or a zone.
- **As a compiler.** Names, borrows (`cam_learn` is last used before `camera_patches`), visibility
  and types were followed by eye and look right; `rustfmt --check` is clean; `live_camera.rs` has
  933 lines; no file held by another crew is touched. Watch the closure `on` in `remember`, which
  takes `&Vec` where a slice is written.

Verdict: send back (rows 11 to 13: a Blackout a person pressed now ends when a sign the show had
heard is let go while something is taught, where before it stayed on)
