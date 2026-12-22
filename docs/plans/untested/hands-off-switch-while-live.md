# Hands: one switch turns them off in a live show, and off stays off

Written 2026-12-22. Not built, not run. This is part 1 of the to-do; the rest is split into to-dos.

Before: hands could only be turned off in *Try your hands*, which a live show closes, and they were on
again after a restart. Now the LIVE LOCK bar has a switch that says **Hands on** or **Hands off**. Off
is kept in the show file.

It is of the never-written-first kind: it is on the live screen and decides what a hand may do. Build
it, run the tests and have it read before it lands. What touches the live show:

- **Blackout:** B does not go by hands. What a sign holds is let go when hands go off, **except a
  blackout**: a wall that a sign keeps dark stays dark until a person ends it (added at the second
  reading, in `send_camera_patches`). With hands on, a fist that opens or a camera that stops still ends
  it, as before: `hand-signs-never-record-and-black-out-only-if-ticked` has that.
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
- `crates/lumap-app/src/editor/live_camera.rs`: hands off does not end a blackout a sign holds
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
- `hands_off_lets_go_of_what_a_sign_holds_but_never_lights_the_wall` (second reading)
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

## Second reading

2026-12-22, by somebody who did not write it. Read, not built, not run.

**Behaviour written at this reading, so it needs a reader of its own:** switching hands off used to end a
blackout that a fist held, so one click could light the wall in front of people. Now everything else a
sign holds is let go and `/show/blackout` is not (`send_camera_patches`, live_camera.rs). It holds for
*Follow hands* and `/camera/hands` too, also when the camera stops while hands are off. Zones are as they
were. Test: `hands_off_lets_go_of_what_a_sign_holds_but_never_lights_the_wall`, in live_tests.rs.

What was read:

- **Saving:** the click goes through `handle_control`, `keep_live` and `write_kept`, the way a projector's
  setting changed live goes. That loads the show's file, puts in only the kept values and writes it with
  `Project::save` (a file beside it, then a rename). Unsaved edits are not written. A file from a newer
  lumap is not touched. A show without a file writes nothing. No earlier version is kept by this write,
  as for every live setting before it.
- **A write that fails** (a read-only file on Windows, a folder that is away) is said in the status line
  and not tried again; the show stays marked unsaved. A setlist that moves on within 2 s of the click
  puts the change in the autosave, not in the show's file. Both are older than this change and are on
  `playlist-keeps-live-changes-when-the-folder-fails` and the to-do it depends on.
- **The next show of a setlist** has hands off in memory only and is not marked unsaved, but `Ctrl+S`
  during it writes the switch into that show's file. A show saved with hands off also turns them off for
  the shows after it.
- **Format:** the field is left out while hands are on, an old show opens with hands on, no schema change
  is needed. A cue does not capture it (`live_addresses`, `capture`).
- **Who can switch hands on in a live show:** OSC, MIDI, a full phone link, an automation, and a zone or
  a cue that was given the address by hand. The show, room, guest and game links cannot. What an automation sets is not
  written into the file; what OSC, MIDI and the phone set is.
- **Undo:** a live click adds no step. It marks the show unsaved until the write 2 s later, and for good
  when the show has no file or other unsaved changes. The autosave does not run in a live show.
- **Projector:** `hands_pill` has one caller, `top_bar_privacy_and_pointer`, whose two callers are the
  editor's top bar (it returns at once there) and the LIVE LOCK bar. Both are drawn into the editor's own
  window from frame.rs. The projector windows are viewports of their own in outputs.rs, which calls
  none of these.
- Held files are untouched. The entry in 0-16.md is under a heading that was there. The changed old
  tests ask for as much as before or more. The to-dos are well formed, no file is over 1000 lines
  (`panels/mod.rs` is at 998), and rustfmt finds nothing.

Could not be confirmed without a build: that everything compiles, and that the lines for
`docs/ordinary-names.txt` are all the names check asks for. They go after "Hands clock":
"Hands off", then "Hands on".

To watch when building, the riskiest first:

1. The new Blackout test, with `a_camera_that_stops_lets_go_of_what_it_held` and
   `a_sign_held_when_hands_are_switched_off_is_let_go`.
2. The keep, hands and playlist tests.
3. Layout and text-size tests of the live bar on a narrow window: it has one more button, always.
4. `hands_off_leaves_the_camera_running_for_a_zone`: a real worker on a machine without hand models.
5. The docs check of docs/reference/osc.md, and `cargo xtask docs` for the site pages.

Verdict: ready for the lane, with doubts (never-written-first: build it, run it, and have the Blackout
lines of this reading read by somebody else before it lands)
