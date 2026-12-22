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

## Second reading 2026-12-22

Read against the source by an agent that did not write it. Nothing was compiled or run.

Checked: every name, field, import and borrow in the diff; every `Zone` and `NightModeConfig`
literal in the workspace has its new field (none missed). `kind` and `movement_wakes` are serde
defaults, left out of the file when unset, and nothing in lumap-core denies unknown fields: old
files open, no `SCHEMA_VERSION` bump, and an older lumap opens a new file (it warns through
`unknown.rs` and drops the two fields when it saves). `movement_wakes` is a command in
`control_room_ext.rs`, as `/ambient/night` is, so it is not in `get_param`/`apply_patch` and a cue
cannot hold it. The recorded cue is empty for a room asleep live: `cue_on_the_wall` asks that the
show owns the stage, and the ambient scene does then. The test light levels follow from
`apply_night_to_post`.

Fixed:

- lumap relaunched while it was in the editor (`Resumed.show` false) never reached `go_live`, so a
  sleeping room's projector windows came back lit. `resume()` puts it to sleep; new test
  `a_sleeping_room_left_in_the_editor_comes_back_black`.
- Countdowns are looked at once a minute, so a one-second stall made one 60 s late and silent until
  morning. Late is now ten minutes, as for timed rules.
- Clippy: a fourth bool in `NightModeConfig`, and a lazy `then` over a plain subtraction.
- Last Light's note said movement ends the dark; it now says using lumap does.

Decided by the lead on 2026-12-22, and written in after this reading (not compiled or run either):

- **Presence.** A restart inside the night's hours starts room presence *Dark*; it comes up when the
  camera sees somebody by the ordinary rules. By day it starts as before. Without a camera picture it
  waits for somebody at the controls or for the morning, and is then run by hand. A person who opens
  the show in the editor is not a restart: presence starts as before. Tests:
  `a_restart_at_3_am_leaves_a_room_that_presence_kept_dark_black_until_it_sees_somebody`,
  `a_dark_start_without_a_camera_ends_with_a_person_or_in_the_morning`,
  `a_room_that_starts_dark_waits_for_somebody_and_counts_no_quiet_before_it`.
- **Every start.** The kept "asleep until" holds for the start with the computer, `lumap show`, the
  watchdog (with a cue or a game too) and a show opened by hand, with or without an ambient scene. The
  recorded cue is then only selected, so its music does not sound in the dark: a person has to press GO.
  Tests: `a_sleeping_room_is_black_however_lumap_starts_and_whatever_it_opens`,
  `a_live_show_that_started_asleep_comes_up_over_a_minute_in_the_morning`,
  `a_show_opened_in_the_night_by_hand_or_for_a_live_show_sleeps_on`.
- **Wake me.** It was a bug: the hold ignored the wake time and kept the room dark to 7:00. "Asleep
  until" is now the earlier of the two and moves when the time is changed. The wall starts up at the set
  time and takes a minute; it is not up beforehand, as Last Light alone would be. For an hour from then
  the room does not fall asleep again, and presence cannot keep it dark. Tests:
  `a_wake_time_before_the_morning_wakes_the_room_then_and_nothing_wakes_it_sooner`,
  `a_wake_time_wakes_a_room_asleep_by_day_and_one_that_presence_keeps_dark`,
  `a_room_asleep_gets_up_in_the_morning_or_at_the_wake_time_if_that_is_sooner`.
- **Asleep at 21:20 with people up.** It stays asleep on movement. The night card already has *Wake
  room* whenever the room sleeps; no code change, one test:
  `the_card_wakes_the_room_by_hand_and_names_a_light_somebody_asked_for`.
- **Night stand-up path light.** The person's own automation wins; the card names it in one line while
  it is on (same test).

Not in this change, for `show-stop-save-and-crash` (D6): Blackout pressed live is written in no file, and
only the watchdog hands it over to the lumap it starts. A restart of the computer (`start_up`) does not,
so a room put to bed with Blackout comes back lit.

Still open: `/ambient/night/movement_wakes` counts as taking the room over by hand (`takes_over`), as
`/ambient/night` does.

For the lane, first: `cargo check -p lumap-core -p lumap-session -p lumap-app --all-targets`, then
`cargo test -p lumap-core night`, `cargo test -p lumap-core presence`, `cargo test -p lumap-session
night`, `cargo test -p lumap-session presence`, `cargo test -p lumap-session resume`,
`cargo test -p lumap-app night_tests`, and `cargo xtask docs` (three guides changed; the site pages are
not made yet). Most likely to fail to compile: `pin_may_ring` in `night_kept.rs` (`take_if`, and
`show` borrowed from `file` until `file.filter`); the closure in `tick_night_mode` that changes `out`
and `rt` together; `bed()` in `watch.rs`; the array of starts in `night_kept_tests.rs`. Most likely to
fail when run: the brightness limits (20 and 60 of 255) in the presence tests, which are guesses.

## Third reading 2026-12-22

Only commit 0362c79a. Read, not built and not run.

Fixed:

- **A dark start could stay dark under somebody's hand.** Touching a control lit it only while the
  camera had sent no picture at all. At night the first picture is often too dark to judge, and then
  presence holds still: a touch did nothing. A touch now lights any room that started dark, in two
  seconds, and presence goes on from there as in any room.
  Test: `somebody_at_the_controls_lights_a_dark_start_whatever_the_camera_sees`.
- **A clock put back kept the room dark by day.** "Asleep until" is a moment in UTC. With the clock or
  the time zone put right from the night to the day, the room slept until the next 7:00 and movement did
  not wake it, also after a restart. Now it wakes, over a minute, as soon as the known hour is outside the
  night's hours, and a start by day forgets the kept time.
  Test: `a_clock_put_right_in_the_night_never_leaves_the_room_dark_by_day`.
- Added: `a_blackout_pressed_after_the_wake_time_stays` and
  `a_game_in_a_room_that_started_asleep_is_dark_until_somebody_plays`.

When the kept time goes: at its time, by day, on any wake by a person or a show, and when sleep is
switched off. Inside the night it is worked out again every frame, so daylight saving moves it. While the
time zone is unknown only the UTC time counts.

A person wakes the room through `person_touched`: a click, key or wheel in any lumap window, the phone, a
MIDI control, or a show address over OSC. Tests: `a_restart_at_3_am_leaves_a_sleeping_room_black`,
`a_sleeping_room_is_black_however_lumap_starts_and_whatever_it_opens`.

For an hour after the wake time the room does not fall asleep; Blackout and *Off* are not touched by
that. There is no "sleep now" button, so nothing of a person's is overruled.

The limits 20 and 60 (of 255) follow from the code, worked out by hand. The grid's white border is about
100 or more in a 64 by 36 picture. At 3 am the wind-down's cap of 0.55 leaves about 59 or more: over 20.
By day all of it is there: over 60. Two seconds into the minute the light is 1/30: under 10, or 51 at
most were it mixed as light: under 60.

Left: in a room that presence made dark in the ordinary way (nobody seen for 15 minutes, no restart),
touching the computer still does not light it, as before this change; the scene's own controls do.

For the lane, run first: `cargo nextest run -p lumap-session -E 'test(/night_kept|presence/)'`. Least sure
of: the game test (its light after the touch is read from `live_game_scene`).

## Last reading 2026-12-22

Only commit aa42789c, by an agent that did not write it. Read, not built and not run.

Fixed, each with a test:

- **A touch after a stalled frame jumped to full light.** The lift moved by the whole time since the last
  frame, so a stall of two seconds or more lit the room in one frame. A frame now moves it half a second
  at most. Test: `a_touch_after_a_stalled_frame_eases_the_light_in_and_never_jumps`.
- **A clock put forward by a day woke the room at 3 in the night.** The kept time had passed. Inside
  another night the room now sleeps on to that night's morning. Test:
  `a_clock_put_forward_into_another_night_does_not_light_the_room`.

The clock, walked through:

- One hour forward or back inside the night: the room stays asleep and the kept time follows the local
  7:00 at the next frame. Forward past 7:00: it wakes over a minute. Back from after 7:00 to before it: it
  is awake already and falls asleep again only after its still minutes.
- A time zone twelve hours away: any hour from 21:00 to 7:00 becomes 9:00 to 19:00, so it wakes. The other
  way it was awake, and stays so until it is still.
- Not covered: lumap is off while the clock or zone goes back, and starts after the kept time but still in
  the night by the new clock. The kept time is forgotten and the room starts awake, at the night's level.

A touch brings the light up evenly over two seconds. The night's cap is laid on after that, so the room
comes up to the night's level only when Evening wind-down is on; with it off it comes up to full.

Not decided by reading:

- **Who is a person.** `note_person` (older than this change) counts a changed `/show/`, `/surface/`,
  `/output/`, `/source/` or `/cue/` value over OSC, and any changed MIDI control, as a person. Decision D12
  says a program is not one. `messages_from_programs_never_wake_a_sleeping_room_and_a_control_does` pins
  the OSC fader, so it was left. aa42789c lets such a message light a dark start as well.
- Waking from *asleep* (`sleep_fade` in `tick_night_mode`) has the same jump after a stalled frame. Left:
  other tests may step over it in one long tick.

`a_blackout_pressed_after_the_wake_time_stays` and
`a_game_in_a_room_that_started_asleep_is_dark_until_somebody_plays` pin what the code did before aa42789c;
they do not fail without it.

## Only a person wakes a dark start, 2026-12-22

The lead's decision on D12. Written after the last reading; not built, not run, read by nobody else.

- A room that lumap **started** dark or asleep has an entry of its own, `person_here`. It is set by
  `person_touched` (a click, a key or the wheel in a lumap window; a phone) and `person_moved` (the pointer
  moved in one). OSC, MIDI and the lab's clicks go through `controls_touched`, which such a room does not
  hear. A window that opens under a resting pointer is no movement.
- Closed as well, for such a room: `/ambient/night`, `/ambient/quiet` and the path-light shortcut called
  `wake_from_sleep` themselves, and an `/ambient/...` message took the room over, which lit a dark start.
  An override that stood from before the start still lights it, as it did.
- Every other room is as it was: OSC and MIDI wake it, and a knocked mouse does not.
- **Not closed.** A room that fell asleep in the night and was *not* restarted is still woken by an OSC or
  MIDI control. The test that pins that, `messages_from_programs_never_wake_a_sleeping_room_and_a_control_does`,
  holds its clock at 21:00, in the night's hours, and was to stay as it is. A cue that a program starts still
  plays on a room that started dark and is not asleep: presence dims only the ambient scene. A safety alert
  let through the quiet still wakes a sleeping room, on purpose (`note_what_comes`). `PhoneRemote` stands
  for whoever holds a phone's token: a program with one counts as a phone.
- Known and on the to-do, not changed: the jump in `sleep_fade` after a stalled frame
  (`night-waking-never-jumps-after-a-stalled-frame`), and a clock put back while lumap is off
  (`night-a-clock-put-back-while-off-keeps-the-room-asleep`). In that one somebody asleep sees the wall come
  up to the night's level (full with Evening wind-down off) before their morning, until the still minutes
  have passed again.

Tests: `a_program_never_wakes_a_room_that_started_dark_or_asleep_and_a_person_does` (OSC over the network, a
MIDI fader, a rule; then the pointer, a key and a phone) and, through the app's window,
`a_dark_start_is_lit_by_the_pointer_or_a_key_and_not_by_the_lab`.

For the lane, first: `cargo check -p lumap-session -p lumap-app --all-targets`, then
`cargo nextest run -p lumap-session -E 'test(/night|presence|quiet|shortcuts/)'` and
`cargo nextest run -p lumap-app -E 'test(/night_tests/)'`. Least sure of: the rule in the first test firing
exactly once, and the app's first frames being dark in the second.

## The last reading 2026-12-22

Commits 15c13aa6 and d814bf86, by an agent that wrote neither. Read, not built and not run.

Changed, nothing of the behaviour:

- `ui_tests/night_tests.rs`: the lab half of `a_dark_start_is_lit_by_the_pointer_or_a_key_and_not_by_the_lab`
  could not pass. Going live opens both projector windows, the harness draws them inside the editor's
  window, and there they read the lab's events as a person's. The test now closes them. Also
  `std::slice::from_ref` for a slice of one clone, which clippy refuses.
- A note on `friends-are-here-cannot-be-ended-by-a-program`: a program with a phone's token wakes the room.

**Stops it from landing:**

1. **lumap's own projector window moves under a resting pointer, and that counts as a person.** The window
   opens a quarter of the way into its display (`unzoomed_spec`, `outputs.rs`) and goes full screen after
   two frames. On Windows winit then reports the resting pointer at a new place in the window, `delta()` is
   not zero, and `person_moved` lights the room. It needs the pointer to rest on the projector's display: a
   computer whose only or main display is the projector, or one that mirrors it. There a restart at 3 am
   would light the bedroom. The comment on `pointer_moved` in `idle.rs` ("which is nobody") covers only the
   opening, not the move.
2. **A program still lights a room that presence started dark:** `/ambient/presence/enabled 0` over OSC,
   MIDI or a rule. `PresenceFlow::tick` then answers full light, in one frame. The guide says a message from
   another program does not light it.

Can wait:

- The lab can press *Wake room* (`night.rs` 48, `studio.rs` 242): `wake_from_sleep` asks nobody who pressed.
- After the lab's last press, a person's pointer and wheel in the editor count as the lab's until they
  click or press a key (`is_the_lab`), so those two do not light a dark start.
- With a camera picture that shows nobody, the morning does not end the dark start (decided), so an
  `/ambient/...` message from a program does nothing by day either until somebody is seen or a person is here.
- Nothing says that Blackout is on when a touch wakes the room under it. Blackout itself stays on.
