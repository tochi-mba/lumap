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
