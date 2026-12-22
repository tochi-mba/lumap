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
