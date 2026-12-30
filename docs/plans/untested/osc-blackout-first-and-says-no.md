# osc-blackout-first-and-says-no: an OSC blackout runs first and is never let go, a refused message is answered, the address table is whole

No test here has been run: the one test run was stopped before it finished building. An
earlier state of `lumap-session` and `lumap-control` passed `cargo check --tests`; edits after
it, and everything in `lumap-app`, have not been compiled. Blackout and OSC from the network
are never written-first work, so before merging: run the tests below, and have a second agent
who did not write this review it.

## Files changed

- `crates/lumap-control/src/lib.rs`, `feedback.rs`: the server hands over what it could not read.
- `crates/lumap-session/src/state/osc_queue.rs` (new; `poll_osc` moved here from `editor_ops.rs`),
  `command_bus.rs`, `control.rs`, `mod.rs`.
- `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs`, `controllers.rs`,
  `crates/lumap-app/src/editor/docs_reference.rs`.
- `docs/perform/control.md`, `docs/reference/troubleshooting.md`, `CHANGELOG.md`, the to-do.

To make again, not done: `cargo xtask reference` (`docs/reference/osc.md`), then
`cargo xtask docs` (`site/docs`). Until then the checks for stale pages fail.

## Tests written (name, and the exact command that runs them)

- `state::osc_queue::tests::*`, 14 tests: all through the UDP server on localhost but one of the
  queue alone; `what_the_server_cannot_use_is_handed_over_with_a_sentence` in `lumap-control`:
  `cargo nextest run -p lumap-session -p lumap-control --all-features --no-fail-fast -E 'test(/osc|flood|refus|server_|translate|datagram|blackout|queue|owner_only|cue_/)'`
- `every_address_the_code_answers_is_in_the_table`, `the_reader_finds_what_the_code_names`, and
  `control_section_learns_midi_and_runs_feedback_and_remote` (extended):
  `cargo nextest run -p lumap-app --all-features -E 'test(/osc|every_address|the_reader_finds|control_section|reference/)'`
- `cargo clippy -p lumap-session -p lumap-control -p lumap-app --all-features --all-targets -- -D warnings`

## To check by hand in the app

- Perform, Control, OSC on: send `/surfce/x/opacity 1`; the card and the status line say why.
- Send `/cue/back` at the first cue: the status line says "Back: already at the first cue".

## To check on the real rig

- Move every fader of a real controller at once and press its blackout: the wall is black at once.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `run_osc` empties the status line while a message runs, to see what the message says there.
  Assumed that nothing a message starts reads `Editor::status`.
- `network_osc_cannot_point_a_widget_at_a_file_and_the_status_line_says_why` (an older test)
  wants the owner-only sentence alone on the status line; `own_words` is there for it.
- `is_so_already` in `osc_queue.rs` names the commands that answer "nothing changed" one by one: a
  new one that is not in it counts as refused when it is sent again.
- The table test reads source text, so a reshaped `match` can hide an address from it.
- A cue with `/show/blackout` 0 written into it by hand lifts a blackout while it fades, as
  before this change: `CueRunner::tick` writes its values every frame.
- UDP itself can lose a packet before lumap reads it; "never let go" is lumap's own queue.

## Left on the to-do

Faders coalesced, `/cue/active` and `/cue/next`, the refusals as a list, MIDI after an unplug,
keys kept across restarts.

## Second reading 2026-12-22

Read, not built: the whole diff, the definitions it uses, and every caller of `poll_osc`. The reader
of the address table was run as a Python copy: 143 rows, 143 addresses in the code, none missing.

**The rule of a frame, as the code has it.** Everything that arrived joins the queue. The newest
`/show/blackout` with a usable value runs first and older ones are dropped as superseded, so on then
off ends lit and off then on ends black. Then, in the order sent: up to 64 of the transport (GO, Back,
stop, pause, resume, GO of a cue, seek), however far back they are, and up to 64 of the rest. Past
4,096 waiting the oldest of the rest go; transport goes only when nothing else is left.

**Fixed.**
- Two older tests would have failed. `osc_game_enabled_refuses_what_is_not_on_or_off_and_says_why_to_feedback`:
  a game refusal was answered on `/lumap/refused` and again on `/lumap/error`; now once.
  `game_sound_numbers_that_are_not_numbers_are_refused_with_a_reason`: a second reason within the
  second never reached the status line; a command's own reason goes there at once again.
- A refusal replaced whatever the status line said, a failed save too. It now stands after it and
  replaces only an earlier refusal (`say_instead`).
- A value or state sent again is no refusal (`is_so_already`).
- `/cue/seek` waited with the faders, so a GO sent after a jump could run before it. It is in the
  transport's line now; of a run of seeks only the newest runs.
- Messages let go are counted and shown on the OSC card; before, only the log had them.
- A refused text is quoted to 32 letters, by the helper the game refusals use.
- `/tool_stage/button` was called an address lumap does not know.
- A refusal that waits for its second asks for a frame; an idle app never said it.
- Would have failed the gate: a public doc linking a private function (rustdoc), a `String` taken by
  value and only read, `format!` collected into a string, `expect` in the new app test (clippy).
- The table test skipped arms rustfmt breaks onto a line that starts with `|`.

**Read and found right.** The answer goes only to the address set in *Send changes to*, never to a
message's sender, once a second in all, so a forged sender reaches nobody. `/lumap/error` heard on
lumap's own port is ignored, so it cannot loop. Nothing sent by a message can read the emptied status
line and lose what was there. None of the 33 rows opens anything: each address was answered before, and
none saves, deletes, opens a file, reaches the Co-Pilot or changes who may connect. No generated file
was edited by hand.

**Not decided by reading.**
- `/record/start`, `/record/toggle` and `/record/active` start a recording from network OSC, against D2.
  They did before this change and were listed before it. `osc-on-the-network-asks-who` owns it.
- A frame is bounded in count (129 messages), not in time. An address that edits the show (a follower's
  pin, the path light) copies parts of it each time. A time budget needs a measurement.
- `/lumap/refused` (older) is not held to one a second.
- More than 256 unreadable messages between two frames are not all counted.
- With *Send changes to* set to lumap's own port every accepted value echoes for ever, as before.

**For the lane, first:**
1. `cargo check -p lumap-control -p lumap-session -p lumap-app --all-features --tests`
2. `cargo nextest run -p lumap-session -p lumap-control --all-features --no-fail-fast -E 'test(/osc|flood|refus|game_s|owner_only|seek|controller_that|datagram|server_/)'`
3. `cargo nextest run -p lumap-app --all-features -E 'test(/osc|every_address|the_reader_finds|control_section|reference/)'`
4. `cargo xtask reference`, `cargo xtask docs`, clippy and rustdoc as in `xtask ci`.

Most likely not to compile: `take_for_frame` and `show_osc_refusal` in `osc_queue.rs` (moves and
borrows); `is_so_already` there (slice patterns against `slot` and `source`); the `answers!` macro in
`osc_addresses_tests.rs` (`include_str!` of a `concat!`).

## Third reading 2026-12-22

Only commit b3b06d9b, mainly `osc_queue.rs` and its tests. Read, not built and not run.

What the queue does, by the code:

- *GO, GO, Back*: run in that order in one frame (a GO guard, off by default, refuses the second GO).
  *Seek, GO*: the seek, then GO. *Stop, GO*: stop, then GO. Past 64 in one frame the rest wait, still in
  order. A seek replaces an earlier one only with no other transport message between them.
- **Blackout.** Only the newest usable one is kept. Older ones are thrown away in the same frame, never
  put back in the queue, so none can flip the wall later. It is outside the 4,096 and outside both
  counts of 64: a queue full of GO does not keep it out.
- *Blackout, GO*: black first, then GO runs and the show moves on in the dark. A cue does not hold
  Blackout, unless somebody wrote it into the file by hand; that one still lifts it, as before.
- A frame runs at most 1 + 64 + 64.
- `run[at]` always points at a seek that is in `run`; the trim cannot go below nothing; the counts
  saturate or are 64 bits wide, and the one sent over OSC stops at the largest `int`.

Fixed: no code. Two tests added: `an_older_blackout_never_runs_after_the_newest_however_full_the_queue_is`
and `a_go_sent_with_a_blackout_moves_the_show_on_in_the_dark`.

Left:

- 64 slow messages can hold one frame, and a Blackout that arrives during it waits for the next.
  The slowest found by reading are GO and seek: each asks every film of the cue to start again at a
  place (one ffmpeg each, reaped on a thread), and seek first lays the earlier cues' values. Next come the
  addresses that edit the show (a follower's pin, the wake time). Not measured.
- The channel between the network thread and the queue has no bound: only a frame that stands still for
  long lets it grow.
