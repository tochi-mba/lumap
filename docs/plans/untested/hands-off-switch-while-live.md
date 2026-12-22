# Hands: one switch turns them off in a live show, and off stays off

Written 2026-12-22. Not built, not run. This is part 1 of the to-do; the rest is split into to-dos.

Before: hands could only be turned off in *Try your hands*, which a live show closes, and they were on
again after a restart. Now the LIVE LOCK bar has a switch that says **Hands on** or **Hands off**. Off
is kept in the show file.

It is of the never-written-first kind: it is on the live screen and decides what a hand may do. Build
it, run the tests and have it read before it lands. What touches the live show:

- **Blackout:** no code of Blackout is changed, and B does not go by hands. But what a sign holds is let
  go when hands go off, so a Blackout that a fist holds through a tie ends at that click, even when
  somebody pressed B meanwhile. *Follow hands* and a camera that stops do the same already; now it can
  happen in a live show with one click. `hand-signs-never-record-and-black-out-only-if-ticked` has it.
- **Live keys:** none is added or changed. H is left, as `shortcuts.rs` was held.
- **The projector:** nothing new is drawn there. With hands off the ring round a hand goes, and paint by
  hand stops; what is painted stays.

## Files changed

- `crates/lumap-core/src/project/camera.rs`: `CameraSetup::hands_off`, left out of the file while hands
  are on, so the schema version stays; `project/params.rs`: `/camera/hands`, 1 is on
- `crates/lumap-session/src/state/hands.rs`: `hands_on`, `toggle_hands`; `Hands::off` is gone
- `crates/lumap-session/src/state/keep.rs`: `/camera/hands` set live is written into the show file
- `crates/lumap-session/src/state/live_checks.rs`: the go-live sheet says when hands are off
- `crates/lumap-app/src/editor/panels/hands_pill.rs` (new), `panels/mod.rs`, `batch7_sync.rs`: the
  switch, drawn from `top_bar_privacy_and_pointer`, which the live bar calls
- `crates/lumap-app/src/editor/live_hands.rs`: off counts at once, while the camera still tells of a hand
- `crates/lumap-app/src/editor/watching.rs`, `panels/steps/try_hand.rs`: use the new switch. *Follow
  hands* is now an edit of the show that Undo takes back
- `crates/lumap-app/src/editor/playlist.rs`: hands off live stay off in the next show of a setlist
- `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs`, `docs/reference/osc.md`
- `docs/interactive/hands.md`, `docs/perform/go-live.md`, `docs/reference/whats-new/0-16.md`,
  `tryout/try-your-hands-on-the-rig.md`
- `todo/`: the to-do is rewritten to what is left, and four are new

## Tests written

`cargo nextest run -p lumap-core hands_are_a_switch_left_out_of_the_file_while_on`

`cargo nextest run -p lumap-session hands_off_is_one_undo_step hands_turned_off_live_are_off`

- `hands_off_is_one_undo_step_in_the_editor`
- `hands_turned_off_live_are_off_after_a_restart`

`cargo nextest run -p lumap-app hands_off hands_turned_off_live a_live_show_has_a_switch`

- `hands_off_in_a_live_show_stops_a_sign_and_nothing_else` (a zone still answers, Blackout still works)
- `hands_off_leaves_the_camera_running_for_a_zone`
- `hands_off_acts_at_once_while_the_camera_still_tells_of_the_hand`
- `hands_turned_off_live_stay_off_in_the_next_show`
- `a_live_show_has_a_switch_that_stops_every_hand` (the click, and the go-live sheet)

Changed: `follow_hands_stops_and_starts_following_them` (the new field, and Undo),
`the_live_lines_come_in_order_and_only_when_they_apply`, and in `project/camera.rs`
`a_setup_round_trips_through_toml` and `old_shows_load_and_roles_resolve_cleanly`.

Worth running beside them:
`cargo nextest run -p lumap-app live_tests live_hands hand_tests playlist docs_reference golive every_control a11y`
and `cargo nextest run -p lumap-session keep hands live_checks`. Then `cargo xtask docs`.

## To check by hand in the app

- Go live, click **Hands on**: it says **Hands off**; click again. The status line says each.
- The bar on a narrow window with Eco, a covered screen and a phone pointer: nothing is pushed off it.
- Off in a live show, close lumap, start it: *Hands off*, and the go-live sheet has the line.

## To check on the real rig

- A fist tied to something, hands off in the live show: nothing happens, at once.
- A film being recorded through the camera goes on without a gap when hands go off and on.
- Off while a hand is painting: the line stops and the paint stays.

## Least sure of

- Nothing was compiled. Names and signatures were read in the source.
- The bar's room: the switch is always there in a live show, also in one that uses no hands.
- `hands_off_leaves_the_camera_running_for_a_zone` drives a real worker with a fake camera and was not
  run; `live.hands.wanted` is read there straight after one `tick_vision`.
- A setlist's next show is not written to, so if the computer restarts during it, hands are on again.
- Hands turned on again while a sign is already being made: it counts as a new press at once.

## Left on the to-do

- H, its line in the list of keys, a place beside the camera pill, a picture of a hand.
- Split off: `hand-signs-never-record-and-black-out-only-if-ticked`,
  `camera-off-stays-off-after-a-restart`, `hands-are-slow-and-the-covered-lens-are-said`,
  `the-phone-switches-hands-on-and-off`.
- `docs/ordinary-names.txt` (held) needs these two lines under "says what it does where it stands", or
  the names check fails:

      Hands off
      Hands on

## Changelog line

A live show has a switch, **Hands on** or **Hands off**: off, no hand draws or makes a sign, while the
camera, a film and the keys go on. It is kept with the show, so it is still off after a restart.
