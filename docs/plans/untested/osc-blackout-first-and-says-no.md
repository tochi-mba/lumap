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

- `state::osc_queue::tests::*`, 11 tests: all through the UDP server on localhost but one of the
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
- An address that answers only "nothing changed" (`/ambient/focus 1` when it is on) counts as
  refused, and its sentence names every possible reason.
- The table test reads source text, so a reshaped `match` can hide an address from it.
- A cue with `/show/blackout` 0 written into it by hand lifts a blackout while it fades, as
  before this change: `CueRunner::tick` writes its values every frame.
- UDP itself can lose a packet before lumap reads it; "never let go" is lumap's own queue.

## Left on the to-do

Faders coalesced, `/cue/active` and `/cue/next`, the refusals as a list, MIDI after an unplug,
keys kept across restarts.
