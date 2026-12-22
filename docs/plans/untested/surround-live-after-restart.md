# Calibrated surround is live after a restart

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-app/src/editor/panels/speakers_start.rs` (new): `use_saved_speakers`, the start-up
  function, not called yet; `SpeakerProfiles::{resolve_outputs, play_through, not_found_note}`.
- `crates/lumap-app/src/editor/panels/speakers_card.rs`: the card plays through the set-up it finds
  once the outputs are read, no longer puts plain stereo in use when it opens, says when saved
  surround speakers were not found, and drops speakers on channels the output does not have.
- `crates/lumap-app/src/editor/panels/settings.rs`: the `mod` line.
- `docs/get-started/window.md`, and four files in `todo/`.

## Tests written

All in `speakers_start.rs`; `cargo nextest run -p lumap-app speakers_start` runs them, and
`cargo nextest run -p lumap-app speakers_card` the card's older ones.

- `saved_surround_is_in_use_after_a_start_with_no_settings_opened` (from the saved file, through
  the start-up function with a made-up list of outputs)
- `a_start_never_replaces_speakers_set_up_while_the_outputs_were_read`
- `a_start_with_nothing_saved_reads_no_outputs_and_changes_nothing`
- `missing_surround_plays_in_stereo_and_the_card_says_so`
- `opening_the_speakers_card_leaves_the_sound_as_it_is`
- `with_one_output_gone_no_speaker_is_left_on_a_channel_that_is_not_there`

The second and third guard the new function; the others also describe what the old code got wrong.
No test starts the whole app: the call in `run` is not there yet.

## To check by hand in the app

- With nothing saved, open Settings, Speakers: it looks as before.
- Save a set-up, restart, open Settings: the card shows it, and a sound playing does not jump.

## To check on the real rig

- Calibrate a 5.1 set, restart, and (once the start-up line is in) play a placed sound without
  opening Settings: it comes from the right speaker.
- Restart with the receiver off: stereo sound, and the card's sentence. Turn it on and press
  **Refresh outputs**: the set-up is back.

## Least sure of

- `#[expect(dead_code)]` on `use_saved_speakers`: it must hold in the normal and the test build
  (no test calls that function, only `use_saved_speakers_with`). It is the first `expect` of this
  lint in the workspace.
- The set-up in use and the saved file belong to the whole process, and `cargo xtask ci` measures
  coverage with plain `cargo llvm-cov` (one process), so the tests that touch them take one lock.
- What a sink does when the layout changes in the middle of a song was read in `sink_pump.rs`
  (it closes and opens again); how that sounds is not known.
- A layout chosen by hand (5.1 on an output Windows calls stereo) comes back as stereo with the
  "not found" sentence only if it was calibrated.

## Left on the to-do

- The start-up path is held by the first crew. In `crates/lumap-app/src/editor/mod.rs`, `run`,
  right after `clean_unsaved_scans(&settings);`, add
  `panels::settings::speakers_start::use_saved_speakers();` and delete the `#[expect(dead_code, ...)]`
  above that function in `speakers_start.rs`.
- Cast files: deleting a person's files is never written-first, so it was not written. It is now
  `cast-files-cleaned-at-remote-stop`.
- Found and added: `saved-speakers-survive-a-new-output`, `phone-walk-speakers-are-kept`.

## Changelog line

Opening Settings no longer puts calibrated surround speakers back to plain stereo, and the Speakers card says when your saved speakers were not found. (Once the start-up line is in, add: they are in use from the start, without opening Settings.)

## Second reading

Read 2026-12-22 by someone who did not write it. Not built, not run.

Checked: every name, signature, field, import and visibility against its source; moves and
borrows in `resolve` and `apply_detected_outputs`; each new assertion and the card's older tests
worked through by hand; `rustfmt --check` clean on the three Rust files; `speakers_card.rs` is
988 lines after rustfmt; `todo.py check` and `check_site.py` pass; no held file and no
`CHANGELOG.md` touched; no new `cfg`, dependency or `unsafe`.

- `#[expect(dead_code)]` holds in both builds as the change stands. A small copy of the same
  shape (an uncalled `pub fn` under `expect`, calling a function the tests do call) compiled with
  rustc 1.97.0 under `deny(warnings)`, as a program and with `--test`. No test may call
  `use_saved_speakers` itself, or the test build fails.
- The thread: only the small `speakers.toml` is read on the caller's thread. The outputs are
  listed on `lumap-saved-speakers`, by `audio_output_formats` in `live_input/os.rs`, one of the
  three platform modules.
- Saving is unchanged: `save_setup`, `upsert`, the path and the file's format are as before. The
  new code only reads the file. A set-up trimmed for a missing output is saved only when a person
  changes something, and then beside the full one, not over it.
- Speakers on channels the output does not have: right to drop. `mix_placed_frame` throws such a
  sample away, so a sound placed there was silent. The saved set-up keeps them.

Fixed: the lock that makes these tests take turns was private to `speakers_start`'s tests, while
two of `speakers_card`'s tests also set the set-up in use (one also writes the sandbox's
`speakers.toml`). It is now `speakers_start::alone`, and those two take it.

For the lane, in order of risk:

1. The call and the `#[expect]` are one change. Adding the line in `run` without deleting the
   attribute fails the build ("this lint expectation is unfulfilled").
2. Until that call is in, the to-do is not done: after a restart sound is still stereo until
   Settings, Speakers is opened. The changelog line must not claim more.
3. In one process (plain `cargo test`, and the coverage step of `cargo xtask ci`), a test that
   draws the Settings window reads the `speakers.toml` these tests leave in the sandbox and could
   still set the set-up in use at the wrong moment. Not seen, only possible; nextest and CI
   cannot meet it.
4. `docs/get-started/window.md` changed, so `cargo xtask docs` has to be run for the site page.

Not confirmed: how a song sounds when the set-up arrives while it plays (once the call is in, a
show that starts with lumap can meet this in its first moments: the sink closes and opens again
if the number of channels changes), and what Windows really lists on the rig.

Verdict: ready for the lane, with doubts (it is half of the to-do until the start-up call is in)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning. `cargo nextest run -p lumap-app --all-features speakers surround`: 9 tests run: 9 passed, with its start-up line in.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
