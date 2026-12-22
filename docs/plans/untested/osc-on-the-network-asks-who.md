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
- (Changed in the second reading.) A stop, pause or Back waited behind other transport messages.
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

## Second reading 2026-12-22

Read, not built and not run: the whole diff, what it uses, `lumap-control`'s OSC reader, `rosc`
0.11.4's decoder, and everything that sets `record_ask`.

**The refusal holds, by reading.** Only `/record/<verb>` reaches the recorder. Patterns, a trailing
slash and `//` are refused by the server, which matches no patterns; other cases and longer addresses
are unknown addresses. Only the first value counts, nested bundles are flattened, and there is no
recording parameter in the project. A toggle is refused in both directions, so it cannot stop a
recording either; the answer now says "Send /record/stop to stop one". The `&String` guard and the
`Vec` against slice comparison should compile.

**Changed here:**

- A stop did wait behind GOs, and those ran first. Now `/cue/stop` and `/cue/pause` run in the frame
  they arrive, and every GO and resume sent before them that has not run is dropped. Back drops them
  too, but starts a cue itself, so at most eight a frame run and more of them wait. Seeks are kept.
- `/record/stop` and `/record/active 0` were ordinary messages: behind a flood of faders they waited
  and could be thrown away. They run in the frame they arrive now, right after a blackout.
- Four new tests: `no_spelling_of_a_recording_gets_past_osc`,
  `a_recording_is_stopped_in_one_frame_behind_a_flood_of_faders`,
  `a_stop_behind_forty_gos_stops_the_show_in_one_frame_and_no_go_runs_after_it`,
  `what_a_stop_a_pause_and_a_back_drop_from_the_queue`.
- `a_go_never_runs_before_the_seek_sent_ahead_of_it` ended with a stop, which now drops its GO: it ends
  with a resume instead, and still wants the exact order.
- The other ways to start a recording moved to `a-recording-starts-only-from-a-person` (priority 1).

The two older tests that count with the new bound still ask for exact numbers; neither is looser.
`docs/reference/osc.md` was not edited by hand.

**For the lead:** a GO and a Back that arrive together now go back one cue further than before, since
the GO never runs. That is the rule as decided; a pause and a stop have no such effect.

**For the lane, first:** `cargo xtask reference`, then `cargo xtask docs`, then
`cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/osc|flood|refus|blackout|queue|seek|recording|stop|pause/)'`,
then the `lumap-app` tests and the clippy line above.

Most likely to fail to compile: `take_for_frame` (the `newest` closure borrows `all` until the loop
moves it); the `frame` and `patch` closures in the last new test (borrowed text in a tuple); the
`tagged` closure in `no_spelling_of_a_recording_gets_past_osc`. Most likely to fail when run: the count
of 14 there, and `is_fading` once paused in the forty-GO test.
