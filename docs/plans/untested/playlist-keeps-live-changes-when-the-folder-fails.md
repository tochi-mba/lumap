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
- Open: a value a controller moved that a cue also sets, and the master, count as the moment and not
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
