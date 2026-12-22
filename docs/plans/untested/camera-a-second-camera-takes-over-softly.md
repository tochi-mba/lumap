# When the main camera is lost, a second scanned camera takes over

Written 2026-12-22 from commit `8f95c5cd`. Not built, not run.

## Files changed
- `crates/lumap-session/src/eyes/handover.rs` (new): `second_camera` and `places_hands` ask the trust table which camera may place hands on which projector; `Feed` says when a camera stopped showing the room; `HandSwap` lets the pointer wait and glide.
- `crates/lumap-session/src/eyes/handover_tests.rs` (new), `crates/lumap-session/src/eyes/mod.rs`.
- `crates/lumap-app/src/editor/moved_handover.rs` (new): the app's side of it. It replaces the handover that was in `moved.rs`; `backup_seen` is deleted.
- `crates/lumap-app/src/editor/{moved,moved_tests,live_hands,watching,camera_use}.rs`.
- `docs/rig/several-cameras.md`, `tryout/use-phone-camera-and-borrow-colour.md`, `todo/camera-a-second-camera-takes-over-softly.md`. `site/docs` is stale until `cargo xtask docs`.

Nothing here changes what light reaches people. `beams.rs`, the dimming and the camera's exposure are not touched; a camera that keeps light out of people's eyes only gets a second reader of the same stream, and is chosen last. A reviewer should confirm that before it lands.

## Tests written
`cargo nextest run -p lumap-session eyes::handover`
- `a_scanned_second_camera_places_hands_only_on_the_projector_it_knows`
- `a_camera_the_table_refuses_never_stands_in`
- `the_second_camera_in_use_stays_and_one_that_keeps_light_from_eyes_comes_last`
- `a_camera_is_lost_after_half_a_second_and_back_once_after_two`
- `the_pointer_waits_and_then_glides_to_the_other_camera_and_back`
- `a_hand_at_a_desk_is_another_hand_and_nothing_glides`

`cargo nextest run -p lumap-app moved_tests`
- `a_hand_goes_over_to_the_second_camera_without_a_jump_and_comes_back_once`
- `a_main_camera_that_stops_hands_over_within_a_second`
- `a_second_camera_that_is_there_for_the_people_is_not_taken_for_hands`
- `five_px_nudge_in_live_show_drops_main_and_hands_over_to_side_within_one_second`, there before: its notice is now compared whole, with the new words.

Run too, because their files changed: `cargo nextest run -p lumap-app live_hands watching camera_use`.

No test covers: a second camera that is off and is started; `hand_from_second` called from `watch_vision` with no main worker; the list of camera uses.

## To check by hand in the app
- Two webcams, one *Main*, one *Second view*, a scan with both, *Show the ring in a live show* on. Go live and knock the main one: the ring glides over, the status line says *Hands now through ...*, and the camera list names what the second camera does.
- *Turn the camera off* during a handover: both cameras go off and stay off.
- With *Follow hands* off, knocking the main camera starts nothing.

## To check on the real rig
- Knock, unplug, freeze (lock the phone) and cover the main camera; time each. Put it back: hands go back once.
- With *Beam dimming* on the second camera, stand in the beam during a handover: the dimming is as it was.
- How far apart the two cameras place the same hand off the wall, and whether one second of glide looks right.

## Least sure of
- `TrustKind::NeverProved` is let through for a camera with its own map from the scan. The table alone says no there, but asking for the quick check as well would take the handover from every rig that only scanned. A check that said *Cannot tell* does refuse the camera.
- A second camera that is off is now started when hands are wanted. Before, it had to be on. It shows in *Camera on*.
- For up to a second the pointer stays, pinch included, while the second camera looks for the hand: a hand taken away at that very moment lingers that long.
- When a stream vanishes outright, the pointer may blink for up to half a second before the main camera counts as lost.
- The app tests feed `watch_camera` made-up times up to 3.1 s ahead; that the hub does not call a camera quiet or frozen by then was read, not run.
- `camera_device` and `watch_wall` name the main camera the same way when the show names none; if the first camera in the list differs, `Feed` watches another one than the worker.

## Left on the to-do
- Held `crates/lumap-app/src/editor/panels/camera_pill.rs` and `panels/show_mode.rs`: show `app.live.moved.notice()` (or a copy of it put in `PanelState`) as the pill's line. The status bar shows it; whether the live view does was not checked.
- Held `crates/lumap-control`: the same line on the phone.
- Held `crates/lumap-app/src/editor/live.rs`, at `let shared = self.vision.as_ref().map(Vision::shared);`: hand paint reads the main camera's report. It needs a source of hands apart from lights and shadows, not a swapped worker.
- *Put it back* is words and not a button: putting the camera back is what does it.

## Changelog line
In a live show, when the main camera is knocked, unplugged or freezes, a second camera from the scan follows your hand in its place: the pointer glides over, the status line says so, and hands go back once the main camera is good again.
