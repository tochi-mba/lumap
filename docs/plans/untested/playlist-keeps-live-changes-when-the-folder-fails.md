# playlist-keeps-live-changes-when-the-folder-fails: live changes of every show of a playlist are kept, or said

Written by reading. Nothing was compiled or run. It is the saving kind: the to-do asks for real runs
by its builder, so it is not done before the commands below pass and a second reader has read it.

It stands on opened-safety-copy-is-autosaved-somewhere (several copies of one show, the commit before).

What is in `Kept.left` (`left_shows.rs`): each show that left the wall with something not in its file.
From the parked commits 7e555b53 and 230a820d came that list, going on in the next round, and the test
trick (folders stand where the new files go). Their merge of two rounds was not taken: a round with
unsaved edits keeps its own copy, and the next round writes another.

| What happens | On the disk | What the person sees |
| --- | --- | --- |
| Folder cannot be written, the playlist goes on | old file; a safety copy with what was changed live in every round | nothing during the show |
| An earlier evening's copy is there too | both, the new one as `-2` | both offered, the newest first |
| Edits nobody saved, then another round | a copy with the edits, and one for the later rounds | both offered in turn |
| The session ends, the folder is back | the file with the live changes; the copy goes unless it has edits | nothing |
| The session ends, the folder still fails or is away | old file, safety copy | one notice naming the shows; the copy is offered at the next open |
| Settings folder cannot be written, the other works | the file: written as the change settles, or as the show leaves | nothing |
| Both cannot be written | nothing: in memory | said when the session ends; closing waits once and says so |
| lumap closed from the show | as when the session ends | as when the session ends, but a notice that all is in a copy is not seen, as lumap closes |
| Power cut after the show left the wall | old file, safety copy | the copy is offered |
| The folder is away and the show comes round again | safety copy | the playlist stops; the notice names the safety copy |

## Files changed

- `crates/lumap-session/src/state/left_shows.rs` (new), `keep.rs`, `safety_copy.rs` (`for_another`),
  `session.rs` (`keep_unsaved` answers), `control.rs` (one line in `adopt_services`),
  `autosave.rs` (`has_safety_copy`).
- `crates/lumap-app/src/editor/playlist.rs`, `mod.rs`, `frame_actions.rs` (both ways to close).
- `docs/reference/troubleshooting.md`, `CHANGELOG.md`.

## Tests written (name, and the exact command that runs them)

In `state/left_shows_tests.rs`. They use `leave_the_wall` and `go_on_in_playlist`, which are new; with
those two reduced to the old `keep_unsaved`, each would show:

- `a_folder_that_cannot_be_written_keeps_both_rounds_beside_an_earlier_evenings_copy`: 0.35 is not in round two.
- `edits_nobody_saved_are_never_merged_with_a_later_round`: the first copy is written over, or no second.
- `where_the_cues_left_things_is_nobodys_work`: the copy holds master 0.4 and is offered.
- `a_folder_still_failing_at_the_end_leaves_it_in_the_copy_and_says_so`: no notice.
- `a_power_cut_after_the_show_left_the_wall_leaves_the_copy`: the unsettled change is in no copy.
- `what_is_kept_nowhere_is_said_and_holds_the_close_once`: closing asks nothing.
- `unsaved_edits_kept_nowhere_are_not_dropped_by_the_next_round`: the edit is gone.
- `another_show_in_a_folder_that_failed_is_not_tried_before_the_show_ends`: its file is written at once.

In the app: `a_playlist_keeps_what_was_changed_live_when_the_folder_goes_away_and_says_where`
(`playlist.rs`), `closing_says_when_what_was_changed_live_in_an_earlier_show_is_kept_nowhere`
(`ask_first_tests.rs`).

"Settings folder cannot be written, the other works" has no test of its own: nothing is written there
then. "The folder is back" is in the first test.

1. `cargo clippy -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`
2. `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/left_shows|opened_copy|safety_copy|autosave|two_windows|save_as|keep|private_here|newer_file|party|versions/)'`
3. `cargo nextest run -p lumap-app --all-features -E 'test(/playlist|ask_first|autosave|closing/)'`
4. `cargo xtask docs` (`troubleshooting.md` changed; `site/` was not rebuilt).

## To check by hand in the app

- Two shows on a stick in a playlist, live, move a soft edge from the phone in each, pull the stick,
  end the show: one notice names them. Stick in, open each: the edge is offered.

## To check on the real rig

- The change of show must not make the picture stop longer than before (a network folder switched off).

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `keep.rs` `nobody_edited`: every value from a controller sets `dirty`, so it cannot say whether
  somebody edited. This compares the show with its file, what is kept live, and the addresses the cues,
  the master and Blackout set. Anything else that differs counts as an edit and is kept whole.
- `go_on_from` puts an earlier round's ambient scene into a show just opened and calls only
  `open_new_sources`, as the parked commit did.
- `take_waiting` builds a `Kept` with `..Self::default()`; `Left` and `Kept` hold each other through a `Vec`.
- `where_the_cues_...` and others count on a version being written on a thread before a folder is moved.

Ways a person could still lose work:

- Closed: an earlier evening's copy in the way; the merge of rounds; a change made less than two
  seconds before the show changes; edits dropped when no copy could be written; "it is in the safety
  copy" said without looking (each copy's mark is read then).
- Closed: the end of a session read each file twice. It is read once, and after one folder has failed
  no other show in it is tried. Two dead folders still cost one time-out each on the draw thread, and
  closing waits that long (`files-written-off-the-draw-thread`).
- Open (Master and Blackout are not in this any more, see the second reading): a value a controller moved that a cue also sets, and the master, count as the moment and not
  as work: in a show that nobody edited they are not in the copy, and closing does not ask for them once
  something live was written into the file. `keep.rs` has always said so of controllers.
- Open: rounds that differ in any other way (a surface moved from a controller, a rule's value) each
  keep a copy. After 20 of one show there is no room, and what comes later is said at the end.
- Open: closing a second time closes, though something is kept nowhere. The notice says so.
- Open: installing an update or a restart by the watchdog does not ask; the notice at the end of the
  session came before it.
- Open: opening another show by hand while live, with changes that wait, does not go through
  `leave_the_wall`; what has settled is in the safety copy, the last two seconds are not.
- Open: the next show's file is opened on the draw thread, so a round in a dead folder waits for that.

## Left on the to-do

The real runs, and a table row for each run. Moving the writes at the end off the draw thread is
`files-written-off-the-draw-thread`.

## Second reading 2026-12-22

Read only: nothing was compiled or run, also not the changes below. This replaces what "Ways a person
could still lose work" says where the two differ. "Copy" is a file in `safety-copies`.

| Case | On the disk before | What the person does | On the disk after | Lost or replaced |
| --- | --- | --- | --- | --- |
| A level set by hand live that a cue also stores | old file | rides it, the show leaves the wall | before: no copy held it. Now: a copy with it | fixed: only a value that some cue stores counts as the cue's |
| Master or Blackout set by hand live | old file | moves Master, then a soft edge | the file with the edge, not the Master | fixed after the lead's decision: Master and Blackout count as set by a person, so closing asks, and a safety copy holds them |
| A cue edited, a new cue, a thing renamed, a surface moved | old file | the show leaves the wall | a copy of the whole show | nothing |
| Opened again by hand, changed, saved; then the session ends | saved file, older copy | ends the session | before: the older live change went over the saved one. Now: the saved file, and the copy | fixed (`saved_by_hand`) |
| The same show open in the window at the end | file, copy | ends, then saves | before: the file changed under the window, and the save turned it back. Now: the file as it was, the copy, and it is said | fixed |
| Another show opened, or a new one, less than 2 s after a fader moved live | old file | Open, New, the lab | before: the movement was gone when nobody was asked. Now: in the file, or in a copy | fixed (`perform`) |
| Kept nowhere, then *Install and restart* | old file | installs | before: gone without a word. Now: it is said and the install waits once | fixed |
| Kept nowhere, closed a second time | old file | closes again | the same | **lost**, and said so in plain words. No way to save it elsewhere: `show-kept-nowhere-can-be-saved-elsewhere` |
| Kept nowhere, and lumap is started again because a live frame is stuck 20 s, or it crashes | old file | nothing | the same | **lost**: a stuck program cannot be asked |
| A folder that does not answer, at the end of a session | copies | ends the show | the same, once it has answered | **the wall stands still**; after 20 s lumap starts again, live. On `files-written-off-the-draw-thread` (priority 1) |
| More than 20 rounds that differ in something not explained | 20 copies | goes on | the same 20 | later rounds are in memory only, said when the session ends |
| Two shows of one file name in two folders | two files | both changed live | two copies | nothing: the name has a number made from the whole path |

Also changed: copies that are missing are written before any show's folder is touched (`write_left`),
so a folder that does not answer finds everything else on the disk; `try_a_copy` takes its name as
`write_new_safety_copy` does; the notice says what a second close loses.

What goes into a show's file without being asked is what went there before: settings under
`/output/`, the ambient scene and the rules (`keep.rs`, and the settings page says so of projectors).
New is only when: also what was changed in the last two seconds, and what waited for a folder, at the
end of the session. A corner moved from a phone and a layer's level never go in.

New tests: `a_level_a_person_set_live_is_kept_though_a_cue_stores_that_address_too`,
`what_waited_is_never_put_over_what_was_saved_by_hand_since`,
`the_file_of_a_show_open_in_the_window_is_not_changed_under_it`; in the app
`installing_an_update_waits_as_closing_does_for_what_is_kept_nowhere`,
`another_show_opened_from_a_live_one_does_not_drop_the_last_change`.

The tests block a folder with folders that stand where the new files go, not with mode bits: that
holds on Windows and as root by reading. Renaming a folder on Windows fails while a file in it is
open: `live()` waits for the thread that writes a version, but not for `look_ahead`.

For the lane, first the clippy command above, then
`cargo nextest run -p lumap-session --all-features -E 'test(/left_shows|autosave|safety_copy|opened_copy/)'` and
`cargo nextest run -p lumap-app --all-features -E 'test(/ask_first|playlist|update_tests/)'`.
Most likely not to compile: the chained tuples in `nobody_edited`; the closure type in
`saved_by_hand`; the partial moves in `go_on_from`.

Decided by the lead, 2026-12-22: a level a person set by hand live is never dropped without a question.
`nobody_edited` has no exception for Master and Blackout any more; only a value that some cue stores
goes unasked. `where_the_cues_left_things_is_nobodys_work` used Master for a cue's level: it uses a
cue's level now. New: `master_and_blackout_are_somebodys_and_closing_asks`, and through the window
`master_set_by_hand_live_is_asked_about_though_a_projector_setting_was_written` (both answers).

### For the last reader

Not yet read by a second person, all by the second reader:

- 012ed162: `autosave.rs` `write_new_safety_copy` and the empty-file check in `offered`;
  `state/safety_copy.rs` `keep_in_own_folder` and the words in `Trouble::notice`.
- 6f944ab0: `state/keep.rs` `as_stored`, `nobody_edited`; `state/left_shows.rs` `try_a_copy`,
  `saved_by_hand`, the first loop and the "open again" branch in `write_left`, the words in
  `say_left`; the call in `state/session.rs` `write_and_adopt`; in the app's `editor/mod.rs`,
  `perform`: the `write_kept(f64::MAX)` at its top and the start of its `InstallUpdate` arm.
- The commit `a hand-set level is never dropped unasked`: the loop in `nobody_edited`.

Every copy is written to a temporary file, flushed and renamed (`autosave::write`), a later round's
over its own earlier one too. That is done only when nobody edited the earlier round
(`go_on_from`): a later round does not hold what was set by hand in an earlier one.

Three ways these could still lose work:

1. Kept nowhere (both folders fail, or 20 copies are there), then a crash, a restart by the watchdog,
   or a second close. Each round with a hand-set Master now takes a name of its own, so a playlist
   that goes round all night in a dead folder reaches 20 sooner.
2. `Left::write` deletes the copy once the file is written, also when the file refused one of the
   changes (a projector renamed on another computer meanwhile): `put_in` only logs that.
3. A level set by hand to just what some cue stores counts as the cue's, and goes unasked.

## Last reading 2026-12-22

Read only: nothing was compiled or run. **STOP**: a live change the show's file refuses is lost without
a word, and these commits brought it in. For a builder who works test-first with real runs.

1. The show that is open: `write_own_kept` (`keep.rs`), `if show == self.project ||
   self.nobody_edited()`, new in 4350804a. When a projector was renamed in the file elsewhere,
   `put_in` only logs the refused change. The file is then not the show that is open, so before these
   commits `dirty` stayed, closing asked and the copy stayed. Now `nobody_edited` looks at `in_file`,
   the file as it was in memory, which takes the change: `dirty` goes, closing asks nothing, and
   `drop_autosave` deletes the copy.
2. A show that left the wall: `Left::write` (`left_shows.rs`), new in 4350804a, deletes the copy after
   the file is written, and `write_left` then drops the show from the list. Nothing is said.

Wanted: `put_in` says what was refused; with anything refused nothing is deleted, and it is said.
The fault with empty files in the plan of `opened-safety-copy-is-autosaved-somewhere` is in this
change's `Left::write` too.

What `nobody_edited` answers, live and with something changed (`in_file` is known). Who moved the value
is not asked anywhere; a cue, a hand and a controller are the same to it.

| Differs from the file | Some cue stores the address | It is what a cue stores | Kept as live (`/output/`, ambient, rules) | Edited |
| --- | --- | --- | --- | --- |
| no | any | any | any | no |
| yes | any | any | yes | no: it is written by itself |
| yes | no | - | no | **yes** (Master, Blackout too) |
| yes | yes | no | no | **yes** |
| yes | yes | yes | no | no |

- With edits from before the show, `in_file` is empty: always edited. Outside a show `dirty` decides.
- A new cue, a cue's values changed, a source swapped, a rename, typed text: edited, as the whole show
  is compared. A surface moved by hand: edited, unless it stands exactly where some cue stores it.
- An edit undone to what the file holds: not edited; done again: edited.
- The last row holds the named case, a hand-set level equal to a cue's. The cue holds that value and
  the file keeps the cue, so no value is gone; what the level was at rest is not asked about.

How it knows that a file was saved since: no time, no counter, no hash. `saved_by_hand` is called by the
save itself, in this lumap, and compares paths. So the 2 seconds of a FAT stick cannot matter. It does
not see a save by another window or computer, nor one under another spelling of the path (upper and
lower case on Windows, a link). There `Left::write` reads the file anew and changes only what waited:
that one projector setting, the ambient scene or the rules can go over a newer one, unsaid.

Also found, able to wait:

- "The playlist stopped. What was changed in this show is in a safety copy" (`playlist.rs`) asks only
  whether any copy exists: untrue when that is an earlier evening's and this one was kept nowhere.
- A copy the person recovered and saved, or discarded, is written again at the end of the session
  (`write_left`: edited, and its copy is not there): old work is offered once more. Nothing is lost.
- After a show that ends with levels where a cue left them, `dirty` is off though the window differs
  from the file, and `in_file` is that window at the next show, not the file.
- When the 20 names are used up in the night, only the log says so until the session ends. No copy is
  deleted to make room. Noted on `show-kept-nowhere-can-be-saved-elsewhere`.

Changed: the notice named only a second close; a second *Install and restart* loses the same work, and
it says so now. The updater's own rules hold: during a show or with a projector window open the
install is still refused in `Updater::request`.

Compiler: nothing found that would not build (`nobody_edited`, `saved_by_hand`, `go_on_from`, `offered`
and every caller were read); no platform `cfg` was added. The tests of the second reader can fail and
go through the real way out; none uses mode bits or file times. None has a file that refuses a change.
