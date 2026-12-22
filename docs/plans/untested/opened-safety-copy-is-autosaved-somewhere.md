# opened-safety-copy-is-autosaved-somewhere: edits to an opened safety copy go to a new copy beside it

Written by reading. Nothing was compiled or run. It is the saving kind: a second reader, then the
build, before it lands.

A show has up to 20 names in `safety-copies` (`autosave::safety_copies`): the one it had, then `-2`,
`-3`. An editor writes over its own copy, else takes the first free name. A copy that is open in
place of the show, on offer, or another window's is never written over.

The show's own file does not change its name: `path` stays the file on the drive that is away, so
Save still means that file, and the copies are found again under it.

## Files changed

- `crates/lumap-session/src/autosave.rs`: `safety_copies`; `written_places` and `recoverable` look at
  all of them; the show's file is read once at most by `recoverable`, not once a copy.
- `crates/lumap-session/src/state/safety_copy.rs`: `is_mine_to_write`, `keep_in_own_folder`,
  `folder_is_away`, the words.
- `crates/lumap-session/src/state/session.rs`, `keep.rs`: one line each, all the names and not the first.
- `docs/reference/troubleshooting.md`, `CHANGELOG.md`.

## Tests written (name, and the exact command that runs them)

`state/opened_copy_tests.rs`, one for each promise. All fail without the change, as `safety_copies`
does not exist; what each would show if only the names existed:

- `edits_to_an_opened_safety_copy_go_to_a_new_file_and_it_is_said_where`: no second file.
- `the_next_start_offers_the_newest_copy_and_never_writes_over_an_older_one`: the first copy is offered.
- `save_as_removes_the_new_copy_only_once_the_file_is_written`: no new copy to remove.
- `an_empty_folder_left_by_an_unplugged_stick_is_not_written_to`: an autosave in the empty folder.
- `with_no_room_for_a_new_copy_it_is_said_once_and_closing_asks`: holds the old behaviour for the
  case where it is still right; it fails if a taken name is written over.
- In the app, from the card: `a_safety_copy_opened_while_the_folder_is_away_is_kept_in_a_new_file_beside_it`.

`with_nowhere_to_keep_the_copy_it_is_still_not_tried_every_frame` was changed: it made one copy on
offer mean "kept nowhere", which is the fault. All 20 names are taken in it now.

1. `cargo clippy -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`
2. `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/opened_copy|safety_copy|autosave|two_windows|save_as|keep|private_here|takes|unused|versions/)'`
3. `cargo nextest run -p lumap-app --all-features -E 'test(/not_opened|autosave/)'`
4. `cargo xtask docs` (`troubleshooting.md` changed; `site/` was not rebuilt).

The folder is moved away with a rename, so the tests need no mode bits and hold on Windows and as root.

## To check by hand in the app

- A show on a stick, edited, lumap ended in the Task Manager, stick out, lumap started with the show:
  open the copy, edit, wait ten seconds. One notice names `safety-copies`; both files are there.

## To check on the real rig

- Nothing.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `offered`: its `LazyCell` type parameter, and `matches!(&**saved, Some(show) if *show == kept)`.
- `write_safety_copy`: the `theirs` closure borrows `self` before the `match` that changes it.
- `an_empty_folder_...`: that a rename back to the old name works at once on Windows.

Ways a person could still lose work:

- Closed: the edits were kept nowhere. An older copy was written over. The autosave made the missing
  folder anew, or went into the empty folder an unplugged stick leaves on Linux and macOS, where the
  stick then hides it. That last one is closed only for a show whose file did not open: a stick pulled
  out while a show from its top folder is open can still leave an empty folder that takes the copy.
- Open: pressing **Save** (not Save As) while the folder is away makes the folder again where the
  system allows it, and the copies go, as it was a save. On Windows a missing drive refuses it. It is
  the person's own choice of place, so it was left.
- Open: two windows that take the same free name in the same moment. The later write wins, and the
  other window takes another name at its next autosave, ten seconds later.
- Open: 20 copies of one show. Then it is said that the work is kept nowhere; none is deleted.
- Open: an opened copy that lies beside the show, where nothing can be set aside (20 names taken), is
  still not autosaved, and it is said (`OPENED_HELD`, which a test holds).

## Left on the to-do

Nothing but the proof.

## Second reading 2026-12-22

Read only: nothing was compiled or run, also not the changes below. "Copy" is a file in `safety-copies`.

| Case | On the disk before | What the person does | On the disk after | Lost or replaced |
| --- | --- | --- | --- | --- |
| Opened copy edited, folder away | copy 1 | edits, waits 10 s | copy 1 byte for byte, copy 2 with the edits | nothing |
| lumap gone, started again | copies 1 and 2 | opens the newest (2), edits | 1 and 2 as they were, copy 3 | nothing |
| Save, the drive is missing (Windows; a mount folder only the system can make) | copies | Save | the same: the save is refused and said, the show stays unsaved, closing asks | nothing |
| Save, and the system lets the folder be made | copies | Save | the folder and the file made anew, the copies deleted | **can be hidden**: under a drive that is mounted there later. To-do `save-says-when-the-shows-folder-is-gone` |
| Two windows take a free name at once | copy 1 | both autosave | before: one copy written over by the other. Now: copies 2 and 3 | fixed |
| Power cut between taking the name and writing the copy | copy 1 | starts again | an empty copy 2, not offered; copy 1 is offered | nothing older |
| All 20 names taken | 20 copies | edits | the same 20 | nothing on the disk; the edits are in memory only, said once, and closing asks |
| Drive back with an OLDER file | old file, copy | opens the show | the newest copy is offered, with its time; Save writes over the old file, which stays as an earlier version | nothing |
| Drive back with a NEWER file (another computer) | newer file, copy | Save | the edits in the file, the newer file as an earlier version | nothing gone, but **replaced without a word**; so in the base too. To-do `save-asks-when-the-file-changed-underneath` |
| A new show whose folder does not exist yet | nothing | Save As | the folder and the file: only an autosave leaves the folder alone | nothing |

Fixed: names were looked at and then written (a rename goes over a file made meanwhile).
`autosave::write_new_safety_copy` now takes the name by making the file (`File::create_new`), and
`offered` passes over an empty file, which would have read as a show with nothing in it. The notice
names the 20 copies as a reason. New test:
`windows_that_look_for_a_name_at_once_never_share_a_safety_copy`.

The changed test holds the to-do's rule and not a convenience: one taken name no longer means "kept
nowhere". Its times and its one notice are as before, and no name is written over.

Checked as compiler: the `LazyCell` parameter (the closure's type is taken from the call), the
borrows in `write_safety_copy`, the 2021 rule that `impl Iterator` does not hold `project`. No
platform `cfg` was added, and no test uses mode bits.

For the lane, first: `cargo clippy -p lumap-session --all-features --all-targets -- -D warnings`, then
`cargo nextest run -p lumap-session --all-features -E 'test(/autosave|opened_copy|safety_copy/)'`.
Most likely not to compile: `offered`; `write_new_safety_copy`; the scoped threads in its test.

Decided by the lead, 2026-12-22: Save never remakes a folder that is gone and never deletes a copy
then. It is built in `save-says-when-the-shows-folder-is-gone` (priority 1), not here.

### For the last reader

Not yet read by a second person: 012ed162, `autosave.rs` `write_new_safety_copy` and the empty-file
check in `offered`; `state/safety_copy.rs` `keep_in_own_folder` and the words in `Trouble::notice`.
What 6f944ab0 and the commit after it change is listed in the plan of
`playlist-keeps-live-changes-when-the-folder-fails`.

Three ways this could still lose work:

1. Save while the folder is gone, where the system lets it be made: the file can end up under a drive
   mounted there later, and the copies are gone.
2. Save over a file changed on another computer: only an earlier version holds that one, and none
   does when the version could not be made (`save-asks-when-the-file-changed-underneath`).
3. All 20 names taken, then a crash before Save As: the edits were in memory only, though it was said.

## Last reading 2026-12-22

Read only: nothing was compiled or run. **STOP**: one fault in 012ed162, for a builder who works
test-first with real runs.

An empty file that only holds a name is passed over by `offered`, but not by the two loops that put
live changes into every copy: `put_live_into_autosaves` (`state/keep.rs`) and `Left::write`
(`state/left_shows.rs`). Both take any `is_file()`. An empty file reads as a show with nothing in it
(`migrate` starts one without a version at 0), and `save_keeping_mark` writes that show back, without
a mark. So:

- Left by a power cut: after the next live change the empty file is a whole file with an empty show in
  it, the newest of all, and is offered before the older good copy. *Recover* and then *Save* puts an
  empty show in the file (the old one stays as an earlier version).
- Another window between taking its name and renaming its copy over it: when this window's write
  lands after that rename, the other's new copy is replaced by an empty show.

Rare (the time of one flushed write), but it is work replaced without a word, and no plan named it.

How a new name is taken (`write_new_safety_copy`):

- "Already there", or any error while something stands under that name: the next name is tried.
- Any other error with nothing under the name (no permission, the folder gone, a full disk): it stops
  at once. The words then name all the reasons, "or", and not the 20 copies alone.
- The copy is written to a temporary file, flushed and renamed over the taken name, so a half copy
  never stands under a real name. One that does not parse is logged and passed over, and hides none.
- A rename that is refused (another program holds the file for a moment): the empty file is removed,
  and that try has kept nothing. An autosave tries again after 5 seconds, then longer; a live change
  again when the next one settles, when the show leaves the wall, and when the session ends. If the
  removal is refused too, the empty file keeps its name for good and is one of the 20.

Compiler: nothing found that would not build. The tests can fail, use no mode bits, and hold when two
file times are equal (the later name wins).
