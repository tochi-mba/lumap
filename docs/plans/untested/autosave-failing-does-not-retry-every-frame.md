# autosave-failing-does-not-retry-every-frame: a failed autosave waits, keeps the work in lumap's own folder and is said once

**No test of this change has been run.** The library code of lumap-core, lumap-sources and
lumap-session compiled, and lumap-session's tests type-checked, in a `cargo clippy` run that then
failed on one lint in `autosave.rs`'s tests. That line was changed and not compiled again: the next
clippy run was killed (signal 9, the machine was out of memory) and the test run after it was
stopped before it ran a test. It writes a person's files: it is not to land before the commands
below pass and a second agent has reviewed it.

## Files changed

- `crates/lumap-core/src/project/save.rs` (new, moved out of `mod.rs`): `Project::save` tries the
  rename three times (250 ms, then 500 ms between); `save_at_once` tries once, for a show.
- `crates/lumap-session/src/autosave.rs`: `Backoff`, `Autosave::mark_failed`, `fallback_path`,
  `written_places`; `recoverable` also looks in lumap's own folder.
- `crates/lumap-session/src/state/safety_copy.rs` (new): where the copy goes, the wait, the words.
- `crates/lumap-session/src/state/`: `session.rs`, `ambient.rs`, `keep.rs`, `versions.rs`, `mod.rs`.
- `crates/lumap-session/src/scan/takes.rs`, `unused.rs`: a scan named only by a copy in lumap's own
  folder is not removed.
- `crates/lumap-sources/src/live_input/os.rs`: `held_by_another_program` (Windows errors 32, 33).

## Tests written (name, and the exact command that runs them)

- `state/safety_copy_tests.rs` (all), and in `autosave.rs`
  `a_failing_autosave_waits_longer_each_time`, `the_copy_in_lumaps_own_folder_has_a_name_of_its_own`,
  `recovery_finds_the_copy_in_lumaps_own_folder`. The crate's other tests must pass too, above all
  `two_windows`, `save_as`, `keep`, `private_here`, `takes`, `unused` and `versions`:
  `cargo nextest run -p lumap-session --all-features --no-fail-fast`
- `project/save.rs` (all): `cargo nextest run -p lumap-core --all-features -E 'test(/project::save/)'`
- `a_sharing_violation_is_told_apart_on_windows_only`:
  `cargo nextest run -p lumap-sources --all-features -E 'test(/sharing_violation/)'`
- `cargo clippy -p lumap-core -p lumap-sources -p lumap-session --all-features --all-targets -- -D warnings`

`save_load_autosave_round_trip` in `state/tests.rs` was changed: it pinned "autosave failed" for a
folder that cannot be written, which is the fault the to-do names.

## To check by hand in the app

- Open a show in a read-only folder, edit, wait half a minute: one notice, work found on reopening.
- On Windows, hold the show's file open in another program and press Save: the words say so.

## To check on the real rig

- Nothing. A save during a show must not make the picture stop (it tries once only).

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `Editor::wrote_autosave`: after work is brought back from lumap's own folder, the copy beside the
  show with the same mark counts as this editor's, so it is written over or deleted. If the lumap
  that wrote both is still running, that is its later work. The same risk was there before for the
  copy that was brought back.
- The exact seconds in `safety_copy_tests.rs` (`tried_at`) were worked out, never seen.
- `read_only` test: as root the folder is not read-only, so there it proves only the usual path.
- The Windows error numbers were not tried on Windows.
- A first failure is not said when the work is safe in lumap's own folder, only the second. That is
  a choice made here, so a sync tool holding the file for a moment raises no alarm.

## Left on the to-do

The card with its two buttons and its UI test, two windows sharing one copy in `safety-copies`, and
`docs/get-started/files.md`. `site/docs` needs `cargo xtask docs`: `troubleshooting.md` changed.

## Second reading 2026-12-22

Read only: nothing was compiled or run, also not the changes below. This section replaces
"Least sure of" where the two differ.

Checked: every delete and overwrite of an autosave or a safety copy, the retry timer, recovery,
the show-mode paths, the words, the changed and the new tests, the platform rule.

Fixed:

- `Editor::wrote_autosave` no longer counts the copy beside the show with the same mark as this
  editor's, and the copy it brought back is its own only while it holds exactly what was brought
  back (`autosave_adopted` keeps the text, not the mark). A lumap still running that wrote it later
  keeps its newer work: beside the show it is set aside, in `safety-copies` it is left alone.
  So an older copy beside the show is offered once more at the next open. `write_kept` takes the
  text again after it wrote the live changes into a copy that was brought back.
- Another window's copy that the folder will not let go (a read-only folder) no longer stops this
  editor's copy: it goes to `safety-copies`, and `write_safety_copy` never writes over the other.
- The temporary file has the process in its name, and a half-written one on a full disk is removed.
- Copies given up or saved are removed in both places (`own_copies`): an older one beside the show
  was left and offered again after *Quit without saving*.
- The status bar said "kept, not saved yet" while nothing could be written; it says "not saved,
  not kept".
- The new log lines and the words of a failed Save name no folder.
- `held_by_another_program` has a pure part tested for Windows on every platform; the time limits in
  `project/save.rs` tests are 700 ms (three tries take 750); the read-only test says when it skips;
  `save_load_autosave_round_trip` also checks that the copy holds the work.

Not decided by reading:

- `write_kept` puts the live settings into another window's copy too, as it did beside the show: it
  reads, changes and writes it whole, so a write by that window in between is lost until its next.
- How `safety-copies` finds its show (on the to-do).

For the lane, in this order:

1. `cargo clippy -p lumap-core -p lumap-sources -p lumap-session --all-features --all-targets -- -D warnings`
2. `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/safety_copy|autosave|two_windows|save_as|keep|private_here|takes|unused|versions/)'`
3. `cargo nextest run -p lumap-core --all-features -E 'test(/project::save/)'` and
   `cargo nextest run -p lumap-sources --all-features -E 'test(/sharing_violation/)'`
4. `cargo clippy -p lumap-app --all-targets -- -D warnings`, its `autosave_tests`, then
   `cargo xtask docs` (`troubleshooting.md` changed and `site/` was not rebuilt).

Most likely not to compile: `put_live_into_autosaves` and `keep_live_in_own_folder` in `keep.rs`;
`write_safety_copy` in `safety_copy.rs`; `make_way_for_autosave`'s new argument.
Run the read-only test once as an ordinary user: as root it skips the part that matters.

### A show whose folder fails (decided by the lead, 2026-12-22)

Once the show's own folder has failed, before or during the show, `autosave_now` and `write_kept` do
not touch it again until the show ends (`waits_for_the_show_to_end`). What is changed live waits in
`Kept` and is put into the copy in `safety-copies`: one write for a change, none when `autosave_now`
has put it there already. `exit_show_mode` and closing write it into the show's file. When that fails
the show counts as unsaved, so closing asks. Tests: `a_folder_that_failed_in_a_show_is_left_alone_until_the_show_ends`,
`what_was_changed_live_is_unsaved_work_when_the_folder_is_still_gone_after_the_show`.

What still writes on the draw thread during a show:

- In the show's folder, while it works: `autosave_now` (`autosave::write`, one file) and `write_kept`
  (the show's file, then each autosave there is, beside the show and in `safety-copies`). The change
  that finds the folder failing costs one failed write there and one in `safety-copies`.
- In the show's folder, also after it failed: only what a person asks for, Save and Save As
  (`write_show`, one try), and the last `write_kept` as the show ends or lumap closes.
- In lumap's settings folder: the safety copy (`write_safety_copy`, from `autosave_now`, from
  `write_kept`, and from `keep_unsaved` between a playlist's shows, which tries the show's folder
  first if it has not failed), `settle_private` (what belongs to this computer), `keep_consents`,
  `keep_room_ambient` and `save_takeover`. The last four are as they were.

`write_kept` also reads the show's file and its autosave from the show's folder before it writes, as
before; after a failure it reads only the copy in `safety-copies`.

When there is no safety copy yet, the first one holds the whole show as it is at that moment, faders
included, as `autosave_now` always did. A file held for a moment by a sync program during a show also
counts as a failure: what changes after it reaches the show's file when the show ends.
