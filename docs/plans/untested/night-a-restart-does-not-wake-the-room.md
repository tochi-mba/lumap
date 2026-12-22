# night-a-restart-does-not-wake-the-room: a room asleep for the night stays asleep, through a restart and through movement

Nothing here has been compiled or run. The change adds an optional field to the show file
(`kind` of a camera zone, `movement_wakes` of the night) and one OSC address, and decides when a
wall is dark: by `README.md` those are kinds of work that need a build, the tests and a second
agent's review before it lands. The lead put this task in the write-first class.

## Files changed

- `crates/lumap-core/src/night.rs`, `crates/lumap-core/src/project/camera.rs`, `project/mod.rs`: the switch, the night's hours, the kind of a zone.
- `crates/lumap-session/src/state/night_kept.rs` (new): `room-night.toml` in the settings folder, asleep until, which countdowns rang.
- `crates/lumap-session/src/state/ambient_night.rs`, `keep.rs`, `room_audio.rs`, `room_time.rs`, `control_room_ext.rs`, `crates/lumap-session/src/resume.rs`.
- `crates/lumap-app/src/editor/panels/steps/ambient/night.rs`, `watch.rs`, `osc_addresses.rs`.
- Tests that build a `Zone` by hand gained its new field: `live_tests.rs`, `watching_tests.rs`, `ambient_follower_tests.rs`, `camera_zones.rs`, `rules_tests.rs`, `game/tests_adaptive_audio.rs`.
- `CHANGELOG.md`, `docs/ambient/after-a-restart.md`, `docs/ambient/day-parts.md`, `docs/interactive/zones-and-gestures.md`, `docs/reference/osc.md`. The `site/docs` pages need `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-core --all-features -E 'test(/night|camera::|adaptive_audio/)'`: the night's hours, the bed by kind and by name.
- `cargo nextest run -p lumap-session --all-features -E 'test(/night|resume|last_light|quiet|room_audio|keep|follower/)'`: `night_kept_tests.rs` has ten, and the rest are the neighbours. Restart at 3 am (started with the computer, and by the watchdog), movement in bed, the switch's dim light, the morning's minute, countdowns, the bed, a file that cannot be read or written.
- `cargo nextest run -p lumap-app --all-features -E 'test(/night_tests|zone_is_said_to_be_the_bed|docs_reference|live_tests|watching_tests/)'`: the line and the switch on the card, the tick on a zone, the address in the guide.

Each fails on the old code: it kept nothing over a restart, woke on movement, woke in two seconds,
rang a countdown at every start, and knew the bed by its name alone. The camera, night-card and
file tests also need names the old code does not have.

## To check by hand in the app

- Ambient, *Evening wind-down*: *Asleep until 7:00* under the switch while it sleeps; *Movement wakes the room at night* under *Wind-down schedule*, off at first.
- Perform, **Control**, *Camera*: *This is the bed* under each zone, and the card still fits the narrow panel.

## To check on the real rig

- Let the room fall asleep in the night's hours, restart the computer with *Start with the computer* on: the wall stays black from the first frame.
- Turn over in bed: black. With the switch on: a dim warm light for about a minute, never the greeting.
- The end hour: the wall comes up over a minute.

## Least sure of

- `pin_may_ring`: `RINGS_ON_TIME_SECS`. A countdown more than a minute late in the night's hours waits for the morning even in a room that is awake, and also when Evening wind-down is off (the hours are then 21 to 7).
- `Resumed::go_live`: it asks for the ambient scene and stops there when no cue was on the wall. That the recorded cue is empty for a sleeping room is read from `cue_on_the_wall`, not seen.
- `night_kept_tests.rs`: light levels are read from `scene.post`, on the reading that the night filter's cap is in `post.master`; the half-way window of the morning depends on it.
- `night_tests.rs` in the app: the clock there is the real one plus 200 s, so the room must still be asleep after three frames.
- `rt.rung.take_if(..)` and the borrow of `show` from `file` in `pin_may_ring`.
- The tick in `watch.rs`: its on-screen words and its accessible name differ (*Zone lit is the bed*).

## Left on the to-do

- Prove it: compile, run the commands above, a second agent's review.
