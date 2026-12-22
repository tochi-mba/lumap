# osc-on-the-network-asks-who: OSC never starts a recording, and a frame runs at most eight GO, Back, stop or seek

**The dangerous kind: commands from the network. Written by reading; nothing here was compiled or
run. A second agent who did not write it reads it, then it is built and its tests are run, before
it lands.** It builds on `osc-blackout-first-and-says-no`, which has not been run either.

What was wrong, by reading: any OSC message `/record/start`, `/record/toggle` or `/record/active 1`
set `Editor::record_ask`, which `record/app.rs` ran as if a person had pressed the button. That is
against decision D2.

## Files changed

- `crates/lumap-session/src/state/osc_queue.rs`: `run_osc` refuses what could start a recording;
  the transport has its own bound.
- `crates/lumap-session/src/state/control.rs`: `recording_asked` (moved out of `record_control`, the
  same rules) and `starts_a_recording`, which refuses anything asked of the recorder but a stop.
- `crates/lumap-session/src/state/editor_ops.rs`: `OSC_TRANSPORT_PER_FRAME`, 8.
- `crates/lumap-session/src/state/osc_queue_tests.rs`: three new tests; two older ones count with
  the new bound.
- `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs`: the words of three rows.
- `docs/perform/control.md`, `docs/perform/recording.md`, `CHANGELOG.md`, the to-dos.

To make again, not done: `cargo xtask reference` (`docs/reference/osc.md`), then `cargo xtask docs`
(`site/docs`). Until then the checks for stale pages fail.

## Tests written (name, and the exact command that runs them)

- `a_blackout_behind_forty_gos_lands_in_one_frame_and_every_go_still_runs_in_order`: without the
  change the first frame runs 41, not 9.
- `osc_never_starts_a_recording_and_says_why`: without it `record_ask` is `Start` or `Toggle` and
  nothing is refused.
- `osc_may_always_stop_a_recording`: guards the other side; its last part (a start sent behind a
  stop) fails without the change.

`cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/osc|flood|refus|blackout|queue|seek|controllers_start/)'`

`cargo nextest run -p lumap-app --all-features -E 'test(/osc|every_address|the_reader_finds|control_section|reference/)'`

`cargo clippy -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`

## To check by hand in the app

- OSC on, send `/record/start 1`: nothing records, and the card and the status line say why.
- Start a recording with `R`, send `/record/stop`: it stops.
- The phone remote's Record button and a MIDI button tied to `/record/toggle` still start one.

## To check on the real rig

- Hammer GO on a real controller and press its blackout: dark at once, and the cues it asked for
  still come.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- **OSC from this computer is refused too**, not only from the network. The queue does not know who
  sent a message, and a message is not a person. Somebody who starts recordings from a Stream Deck
  through Bitfocus Companion loses that button; a MIDI button or `R` still works. For the lead.
- A toggle is refused while a recording runs as well: `/record/stop` is the way to stop.
- A stop, pause or Back behind more than seven other transport messages now waits a frame or more.
- GO messages still waiting when another show is opened are dropped with the old editor, as before;
  with the lower bound more can be waiting.
- `[first, verb] if first == "record"` in `starts_a_recording`: a `&String` against a `&str`.
- `assert_eq!(waiting, go_to[ran..])` in the first test: a `Vec<String>` against a `[String]`.
- The first test assumes each GO of a cue with no fade makes it `cues.current` at once.
- Eight messages can still be slow ones; how long they take has not been measured.
- Not closed here: a rule, a hand sign, MCP and the Assistant can still start a recording.

## Left on the to-do

Who is sending, the list of allowed senders, the yes for words on the wall (each designed there, none
written), and a rule that an OSC message sets off. The rest of the audit became five to-dos.
