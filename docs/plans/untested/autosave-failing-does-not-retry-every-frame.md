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

## Third reading 2026-12-22

Read only: nothing was compiled or run, also not the changes below.

Fixed:

- Changes left waiting for the end of the show were written over what the person had saved since: an
  edge moved on the phone, saved, changed another way and saved again went back when the show ended.
  A save now clears what waits (`write_and_adopt`), as it holds all of it.
- The live changes were put into any copy of this editor in `safety-copies`, also one older than its
  copy beside the show, which was then the newest and offered first. Only its latest copy
  (`autosaved`) is built on; otherwise the whole show is written.
- The end of a show that could not write because the settings folder failed, and a show's file that
  could not be read as a show, did not count as unsaved unless something else had said so.
- The read-only test skipped its checks as root, unseen (nextest hides what a passing test prints). As
  root a folder now stands where the copy should go, and the same checks run.
- New tests: `a_save_by_hand_in_a_show_tries_the_folder_that_failed_and_nothing_older_is_written_after_it`,
  `an_older_copy_of_its_own_is_not_built_on_when_the_folder_fails_in_a_show`.

What is on the disk, and what the next start offers. "Copy" is the one in `safety-copies`.

| What happens | On the disk | Offered at the next open |
| --- | --- | --- |
| Folder fails before the show, unsaved edits, then a crash or power cut | old file, copy with the edits | the copy |
| Folder fails in the show, crash more than 2 s after the last change | old file, copy with the live changes | the copy |
| The same, less than 2 s after a fader moved | that last movement is nowhere (as before) | the copy without it |
| Folder and settings folder both fail, crash | old file; the changes were in memory only | nothing: lost |
| Folder comes back in the show, crash before the end | old file, perhaps an older autosave beside it, copy | the later by file time; a share whose clock is ahead can put the older one first, the other stays |
| Show ends, the write works | file written and flushed, then the copy deleted if the file holds everything | nothing, or the unsaved rest |
| Show ends, the write fails | old file, copy; the show is unsaved | closing asks; after a crash the copy |
| Closed with *Quit without saving* | old file | nothing, as asked |
| Folder still away at the next start | copy | nothing is said: the show does not open, and the copy is offered only once it does |
| Power cut, folder back, the room starts live again and writes newer live changes to the file | newer file, older copy | the older copy, with the time it was saved: *Recover* replaces the newer show in the window, not in the file |
| Power cut in the seconds after a save to a stick or a share | the copy is deleted after the file's own flush, but the folder entry is not flushed | perhaps the old file and no copy |

`recoverable` compares contents, never dates, with the show's file; dates only choose between the two
autosaves. Nothing is replaced without the question. Two untitled shows never use `safety-copies`; they
share the one draft (its own to-do). Shows of one name in two folders have two copies. *Save As* over
another show's file is the one way found, besides those already on the to-do, to be offered another
show's copy (now on the to-do).

Retries, by reading: `autosave_now` runs once per finished edit; `write_kept` sets `last` to `None`
after a failed folder, so nothing is due until the next change; `write_autosave` waits by `Backoff`;
`keep_unsaved` runs once per show of a playlist; `keep_consents` pauses 3 s and is said once;
`keep_room_ambient` runs once per finished edit. Two are not "said once", both as before this change:
while something private cannot be kept, `write_kept` asks `settle_private` again every 2 s and says it
each time; `save_takeover` writes for each message of an ambient fader, which can be once a frame while
it moves (now on `files-written-off-the-draw-thread`).

Writes for one live change in a healthy folder: the show's file, and its autosave if there is one, as
before. One more only while a copy in `safety-copies` is still there after the folder came back.
`put_live_into_autosaves` and `write_safety_copy` read an autosave once more than before.

Left as it is: leaving the show says "editing" over the words that the live changes were not saved; the
star in the title and the question at closing remain, and the notice comes with the second failure.

A playlist's next show is not the end of the show (decided by the lead): the failed folder is tried again
only when the whole live session ends, or the person saves. `follow_in_playlist` carries what waits from
show to show; another round of the same show goes on with it, in the same copy, and the end writes every
show that waits, one try each. When the first round had edits nobody saved, its copy is added to and never
deleted by the later round, so it is offered at the next open. A folder that cannot even be read stops the
playlist at that show, as before: the next round cannot open its file. Tests:
`two_rounds_of_a_show_in_a_failing_folder_keep_the_live_changes_of_both` (`editor/playlist.rs`),
`a_playlist_keeps_an_earlier_rounds_unsaved_edits_and_writes_every_show_at_the_end`. Also not compiled:
nobody but its writer has read this part.

For the lane: the commands of the second reading, then once more
`cargo nextest run -p lumap-session --all-features -E 'test(/safety_copy|keep_tests|private_here/)'` as root
and as an ordinary user. Most likely not to compile: the `held` filter in `keep_live_in_own_folder`.
For the playlist: `cargo nextest run -p lumap-app -E 'test(/playlist/)'`.

## The last reading 2026-12-22

Read only: nothing was compiled or run. Read: commit 7e555b53, every function it touches,
`assistant_undo::revert_value`, `autosave::recoverable`, and the two ways lumap closes.
Changed: the comment on `Earlier::and`, which promised everything; it does not keep an order.

Faults found and not fixed, the worst first:

1. Kept nowhere, and not said. A playlist opens its shows without offering a copy left by an
   earlier evening. That copy is then somebody else's (`keep_in_own_folder`, `safety_copy.rs`), so
   nothing of this evening is kept beside it. For a show that has left the wall the changes are then
   in memory only; `write_left` (`keep.rs`) tries once, drops them, and calls `problem`, which does
   not make the show unsaved. Closing lumap straight from the show (`handle_close_request`,
   `agree_to_stop_live_show`) therefore closes without a question. The same when the settings folder
   fails too. The show on the wall does ask.
2. `Earlier::and` loses an unsaved change of order (surfaces, cues) of the first round:
   `revert_keyed` merges items by id and never their order. `keep_unsaved` writes that over the first
   round's copy at the next change of show.
3. Both rounds changed the same value: the later round wins, and nobody is told. A cue's level
   counts as a change. A value set live to exactly what the file has is taken for unchanged, and the
   copy keeps the first round's. Lists without ids are one value.
4. A surface renamed in the first round and moved by a cue in the second is in the copy twice, under
   both names. One deleted in the first round comes back in the same way.
5. The copy holds the levels the cues left, so it differs from the file though nobody edited: it is
   offered at the next open, and closing asks. *Recover* then brings back the end of the show.
6. `write_left` says "It is in lumap's safety copy" when a copy existed as the show left the wall,
   also when the last write to it had failed.
7. The end of the session reads each waiting show's file twice (`lost_by_saving_over`,
   `Project::load`) on the draw thread, before any write. A dead share can hold it for two time-outs a
   show, and the show on the wall adds its own. It ends, unless the system never answers.

Found right: `Kept.left` holds one entry for each file, however long the playlist loops. The tests put
a folder with something in it where the temporary file and the autosave go; creating a file there and
renaming over it fail for root too.
