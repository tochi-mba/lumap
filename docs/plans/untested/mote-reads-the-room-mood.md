# Mote follows the room's mood

Written 2026-12-22. Not built, not run.

A switch in Mote's settings lets the slow mood of the room set its pose and mood. The show, its
undo history and its file keep Mote's own; only the picture is told. The switch is off until
somebody turns it on, and is not saved.

## Files changed

- `crates/lumap-core/src/companion/mood.rs`: `suggested_pet_pose` takes the room too, so Mote
  greets when it was asleep and does not fall asleep on somebody who just came in
- `crates/lumap-session/src/state/mote_mood.rs` (new), `mote_mood_tests.rs` (new), `state/mod.rs`
- `crates/lumap-session/src/state/companion_runtime_life.rs`: what the mood is read from is now
  `room_mood_input`, shared by the companion and Mote; the companion's values are the same
- `crates/lumap-session/src/state/ambient_presence.rs`: presence, when switched on, also wants the
  camera for a Mote that follows the room
- `crates/lumap-session/src/last_light_room.rs`, `crates/lumap-sources/src/last_light_src.rs`:
  the way to the drawing thread that Last Light and Borrow a Colour already use carries `pets`
- `crates/lumap-sources/src/pet.rs`, `lib.rs`: Mote wears what it is told where it stands, and
  lands before it does so
- `crates/lumap-app/src/editor/panels/steps/pet_illusion_ui.rs`: the switch and its line
- `crates/lumap-app/src/editor/ui_tests/residents_tests.rs`
- `docs/design/creatures-and-illusions.md`, `docs/developers/companion.md`

## Tests written

`cargo nextest run -p lumap-core mote_sleeps_in_an_empty_room`

- `mote_sleeps_in_an_empty_room_and_wakes_for_whoever_comes_in`

`cargo nextest run -p lumap-sources pet::`

- `mote_wears_what_the_room_asks_where_it_stands_and_then_its_own_again`
- `a_mote_in_the_air_lands_before_it_falls_asleep`

`cargo nextest run -p lumap-session mote_mood`

- `over_an_evening_mote_curls_up_in_an_empty_room_and_sits_up_when_somebody_comes_in`
- `the_picture_of_mote_is_the_one_the_room_asks_for`
- `a_pose_set_any_other_way_wins_and_mote_stops_following`
- `a_show_has_mote_until_it_gives_the_room_back`
- `only_a_mote_on_the_wall_uses_the_camera_and_only_with_presence_switched_on`

`cargo nextest run -p lumap-app the_switch_lets_mote_follow`

- `the_switch_lets_mote_follow_the_room_and_a_pose_picked_by_hand_turns_it_off`

Run again, because `room_mood_input` was taken out of the companion's tick:
`cargo nextest run -p lumap-session simulated_evening`

## To check by hand in the app

- Interactive, *Add Mote Pet*, put it on a surface, turn on *Mote follows the room's mood*: the
  line under it says what Mote does now, and Mote does it with the drawing thread on.
- Tab reaches the switch and Space turns it.
- Pick a pose: the switch goes off and the line says "Set by you."

## To check on the real rig

- With *Wake on camera motion* on, leave the room: Mote curls up. Come back: it waves, then sits up.
- A Mote on patrol falls asleep where it stands, on the ledge, and walks on from there.

## Least sure of

- The times in the evening test were worked out by hand from the mood's time constants.
- `a_show_has_mote_until_it_gives_the_room_back` takes it that a cue with no fade, last in the list,
  gives the room back within a tick or two.
- The UI test picks the last "Idle" on screen as the one in the open list.
- Any song playing counts as a show here (`show_has_the_room`), so Mote keeps its own pose under it.
- When the switch is turned off, a Mote that was moved by following goes back to its own place at
  once: a jump, seen only by who pressed it.

## Left on the to-do

- Saving the switch in the show, and on for a new pet. That is an optional field of `PetConfig`, so
  the show file's format: a built change, not a written one. The test that an old file opens with
  it off belongs to it.
- When a rule or OSC set the pose, the line still says "Set by you."

## Changelog line

Mote can follow the room's mood: it greets whoever comes in and curls up when the room is empty.

## Second reading

Read 2026-12-22 by somebody who did not write it. Not built, not run.

**The camera.** `Editor::presence_wants_camera` is the only line. *Wake on camera motion* is still
asked first, so with it off this switch opens nothing. *Turn the camera off* lends every camera away in
the hub, and `CameraHub::ensure` then gives nobody a picture, so that wins too. But with *Wake on camera
motion* already on and an empty ambient scene (no pieces, no Last Light) the camera is closed today,
and turning on Mote's switch opens it. It then stays open under Blackout, at night and during a
show, as it does for an ambient scene with pieces: that line never asked for any of them. Two more
things start with it in such a show: the rules hear "room empty", and OSC hears the presence state.
Whether that is wanted is a choice for the lead. To take it out: delete the last arm of
`presence_wants_camera`, the new test and the two camera sentences in the docs; Mote then reads
presence only where an ambient piece or Last Light already does. The files the first crew holds
(`ambient_room`, `ambient_night`, `private_here*`) were not edited.

**Show, undo, autosave.** `tell_pets` writes `Editor::mote` and hands a map to
`SourceSet::set_last_light_room`, nothing else: no `edit`, `commit`, `set_param` or file. The new field
is not in the project. A new show is a new `Editor` with an empty one, and `adopt_services` was not
touched and does not carry it.

**The companion's mood inputs** are the same expressions in the same order, field by field; Mote has a
`MoodState` of its own, so the companion's greeting is not used up by it.

**Pose changes on the wall.** There is no easing: a pose steps from one picture to the next. A pose is
kept 20 s, but a greeting comes and goes at once. A greeting needs a room that had come to rest (180 s
as set, 1 s at the least), so that is at most about two steps a second at the extreme setting and
two in three minutes as it comes. A show or a song that starts or stops switches at once too, with no hold;
that needs somebody to start and stop it. Only Mote's own small shape changes, never the wall.

**The numbers of the tests** were worked again, the evening with a script outside the repository:
Idle/Curious, asleep from second 120, Greet at 200, Sit at 202, Idle/Curious from 242. They hold.

Fixed:
- a Mote that is on no surface somebody can see no longer asks for the camera (Last Light has the
  same rule); the evening test puts it on one, and a new test holds this and the switch's limits
- the mood is held during a greeting too: a mood on the edge between two could have changed it, and
  started its movement again, on every frame of the greeting

For the lane to watch:
- `retain` in `tell_pets` borrows `self`, `mote.room` and `mote.following` at once: separate fields of
  a local, so it should pass
- "the last Idle on screen" is the way `residents_tests.rs` picks "wall-left" already; it rests on the open
  list being last in the accessibility tree. If it fails, open *Mood* and pick "Calm" the same way
- `docs/ordinary-names.txt` needs no line: *Mote follows the room's mood* holds the term Mote, and the other new
  words are sentences. The site's pages have to be made again (`cargo xtask docs`)
- on the rig: Mote goes back to its own place in one jump when a show starts or the switch goes off
- the camera mark says "Watching for people, for Ambient." when only Mote asks

Verdict: ready for the lane, with doubts (whether Mote's switch may open a closed camera in a show where Wake on camera motion is on but nothing used it: the lead decides before it lands)
