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
- The tests take turns through a lock of their own. `speakers_card`'s tests also set the
  process-wide set-up, so under plain `cargo test` (one process) they could meet; under nextest
  they cannot.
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
