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

## Second reading

Read 2026-12-22 against the source, by somebody who did not write it. Nothing was built or run except `rustfmt --check` and `todo.py check`.

**Fixed, in one commit**
- A second camera that lumap had started stayed on after nothing followed hands any more, until the main camera was back: `choose_hands_camera` asked for a live show and *Follow hands*, not for something that follows hands. Now `follows_hands_live` decides, and the handover ends in the same frame.
- *Turn the camera off* closed the second camera in the hub, but its worker held the stream for up to half a second longer, and for as long as a check of the wall lasted. The worker now goes in the same frame.
- A spent action camera that was off counted as one that may be started, and after a battery change that costs its one picture. An action camera that is off is now never started.
- The pointer no longer waits where it was when nothing follows hands (*Follow hands* just switched off).
- The guide said that the pointer keeps what it holds and its menus. In a live show menus, wall buttons, grabbing and corners are paused, so those words are gone.
- The nudge test sets `at_the_wall`, as a show that follows hands has it. New test: `the_second_camera_is_let_go_at_once_when_cameras_go_off_or_nothing_follows_hands`.

**What was asked**
1. *Cameras that start by themselves.* Only a *Second view* camera that looks at the wall and has its own map from the scan, on an enabled projector, in a live show that follows hands, while the main one is lost. A USB, phone or network camera is started, with its kept password; an address that waits for a person's yes still waits, because the hub's opener refuses it. *Turn the camera off* and lending win twice: `how_it_is` refuses a busy camera, and `CameraHub::ensure` gives nothing for a lent one. "Off" for one camera alone exists only as lending; one that is merely not in use is started. *Camera on* lists every camera that sends pictures, so it is true that the second one is on; what it is used for is overstated (on the to-do).
2. *Light off people.* `beams.rs` and `lumap_session::beam` are untouched. The hub keeps one stream a camera; the handover's `ensure` and the beam's come in the same frame with the same time; pictures are read as "the latest" and not taken away; no exposure is set (`set_the_camera_for_hands` takes the desk's or the wall's worker only); the handover never closes or restarts a stream, and the beam asks for its own each frame. What remains is processor time for one more hand model: a late judgement leaves the projector dark, which is the safe side. Measure it on the rig.
3. *Scan map without a quick check.* A camera moved more than 12 px while it was off is believed, and the pointer is then in the wrong place: `camera-second-one-moved-far-is-not-believed`. In a live show the pointer draws the ring, shakes a snow dome and counts as somebody in the room, and nothing else. Signs, the fist, Blackout, cues, zones and paint read the main camera's report alone, and stay with it, also while it is knocked.
4. *A lingering pinch* cannot drag or paint: hand paint does not read the pointer, and corners, grabbing and menus are paused in a live show.
5. *Flapping.* A main camera that is good and bad every second stays lost: it needs two seconds on end, by both checks. One handover, one line. A second camera that fails is chosen again about once a second: `camera-second-one-that-fails-is-left-to-rest`.
6. *Tests.* The nudge test compares the exact words; that is stricter than before. The hub calls a camera quiet after 3 s without a picture, and only looks when `ensure` is called with that time. The side camera is asked at 0.5, 1.0 and 2.5 s and gets a new picture before each, and is not asked at 3.1 s; the main one is never asked by these tests. So neither goes quiet, and frozen needs 30 equal pictures. The numbers of the glide, the feed and the map (0.3 and 0.7 across) were worked by hand and hold.
7. *Held files* are untouched. No file is over 1000 lines. No new name for `docs/ordinary-names.txt` was found, but `cargo xtask docs` has to be run and says for certain.

**Merging with this crew's other two** (`git merge-tree`; each merges with this branch without a conflict)
- `w4/game-mode-follows-hands-by-itself`: git says nothing and the result is wrong. In `watching.rs`, `asked`, change `self.live.hands.at_the_wall = hands;` to `self.live.hands.at_the_wall = used && !off;`. Else a second camera is started for a game that never hears it.
- `w4/hands-off-switch-while-live`: nothing to change. This branch no longer reads `hands.off` itself; `at_the_wall` has it from `off` in `asked`, which that branch sets from `hands_on()`.
- Those two conflict with each other in `live_hands.rs` and `live_hands_tests.rs`. In the tests keep both sides. In `live_hands.rs` keep the game branch's `for_the_show`, `only_for_a_game` and `without_hands`, and write:

```rust
    pub(super) fn for_the_game<'a>(&self, seen: &'a Seen) -> Cow<'a, Seen> {
        let off = !self.editor.hands_on();
        if !(off || self.editor.hands.trying) {
            return Cow::Borrowed(seen);
        }
        let mut heard = without_hands(seen).into_owned();
        if off {
            heard.depth.hands.clear();
        }
        Cow::Owned(heard)
    }
```

  and in `hand_cursor`: `if !self.editor.hands_on() || self.only_for_a_game(seen) || !self.allow_hand_cursor(seen) {`.

**Watch when it compiles**: the borrows in `choose_hands_camera` (`w` across `end_handover`) and `wait_for_the_hand`; the closure `other` in `keep_second_camera`, used before `stream` moves; clippy on the three-part rank in `second_camera`. The app tests start a real vision worker and sleep 1.1 s of real time. On a loaded computer the first one is the likeliest to be late: more than a second between `carry_over` and the two reads after it fails it.

Verdict: ready for the lane, with doubts (a second camera moved far is believed, and one that fails is asked again every second: both are to-dos, and should be done before this is tried with a network camera or in front of people)
