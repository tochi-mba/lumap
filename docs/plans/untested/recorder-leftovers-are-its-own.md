# recorder-leftovers-are-its-own

Written 2026-12-22, not built or run. **The dangerous kind**: it deletes and renames files in a
folder a person chose. It needs a reader who did not write it before it lands.

What was decided:

- **A mark, not a name.** Every part file lumap means to tidy later gets `<file>.lumap-mark`
  beside it. Cleanup starts from the marks and looks at nothing else. A name was not enough: a
  musician can own a `Song - take 03.recording.mp4`.
- **The mark is also the "being written" sign.** The writer holds the system's lock on it, which
  ends with the process. The one-minute rule stays as well, for the mark and for the file.
- **Films an older lumap left have no mark, so they are never touched.** They are not lost
  either: the log and the result of the next recording in that folder name them, say that they
  play, and say to take `.recording` out of the name to see them among the takes. Only a name
  shaped like a take is told of. The sentence comes back with each recording until the person
  renames or moves the file.
- **An older lumap's `.sound.tmp` is left alone and not told of.** It is a half-made copy of a
  film that is there; the cost is disk space.
- **A card pull writes `.card.tmp`** and no longer a recording's part name. It has no mark, so
  a pull that was interrupted leaves its half clip behind, for the person to delete.

Fault 5 was already mended when this was started (commit 55fee0f gave the players made for tests
a folder of their own), so only the test that holds it there is new.

## Files changed

- `crates/lumap-sources/src/recorder/mark.rs` (new): `FileMark`.
- `crates/lumap-sources/src/recorder/files.rs`: `leftovers`, `finish`, `Leftovers`.
- `crates/lumap-sources/src/recorder/writer.rs`: puts, holds and takes away the mark; the note.
- `crates/lumap-sources/src/recorder/sound.rs`: `lay` marks the film it adds music to.
- `crates/lumap-sources/src/recorder/card_film.rs`: the `.card.tmp` name.
- `crates/lumap-sources/src/recorder/mod.rs`: declares `mark`.
- `crates/lumap-sources/src/recorder/tests.rs`, `crates/lumap-sources/src/voice_tests.rs`: tests.
- `todo/`: this to-do cut to faults 1 and 5, four new ones for faults 2, 3, 4 and 6.

## Tests written

`cargo nextest run -p lumap-sources recorder:: voice::`

- `recorder::tests::a_new_recording_finishes_only_what_lumap_left_and_touches_nobody_elses_film`:
  the real writer, started in a folder holding a recording cut off by a crash, a person's
  `something.recording.mp4` and `something.sound.tmp`, an older lumap's leftover, a card pull's
  part file under both names, a half-made film with sound, and a film another lumap is writing.
  Every file is two hours old. It compares the whole folder, names and bytes.
- `recorder::files::tests::a_film_that_is_being_written_is_not_a_leftover_however_old_it_looks`
- `recorder::files::tests::only_names_like_an_unfinished_take_are_told_of`
- `recorder::files::tests::interrupted_recordings_are_finished_the_next_time` (changed: its
  leftovers now have marks, as real ones do; more cases)
- `recorder::mark::tests::a_mark_is_held_by_one_and_stays_until_its_file_has_gone`
- `voice::spatial_voice_tests::a_player_made_for_tests_never_tidies_the_shared_temporary_folder`

## To check by hand in the app

- Put a copy of any film in the recordings folder as `mine.recording.mp4` and as
  `Song - take 03.recording.mp4`; wait a minute; record and stop. Both are still there, and the
  result names the second only.
- End lumap from the task manager while it records; wait a minute; start it and record again.
  The first film is there as an ordinary `.mp4`, with no `.recording.mp4` and no `.lumap-mark`.
- Record with music and look in the folder afterwards: no `.lumap-mark`, no `.sound.tmp`.

## To check on the real rig

- The second check above on Windows, with the real ffmpeg, and once with the folder on a USB
  stick or a network drive (locks may work differently there).
- Pull a clip off the camera's card while a second recording starts: the clip arrives whole.

## Least sure of

Every line where a file is removed or renamed:

- `files.rs`, `finish`: removes an empty part file; removes the part file after `tidied`;
  renames the part file onto the finished name when it cannot be tidied (this would replace a
  file a person put at that very name while it recorded; as before).
- `files.rs`, `finish_marked`: removes an empty marked part file; removes a marked part file
  after `tidied` made a film that is not empty; removes a marked `.sound.tmp` when its `.mp4`
  is there. ffmpeg is told to overwrite (`-y`), so a file that appears at the finished name
  between the look and the write is replaced; as before.
- `mark.rs`, `FileMark::put`: removes a mark that cannot be locked. `FileMark::settle`: removes
  a mark whose file has gone.
- `sound.rs`, `lay`: renames the film with music over the silent one; removes its own temporary
  file when that fails. It writes over a `<take>.sound.tmp` that is there already; as before.
- `writer.rs`, `open_in`: removes the part file it just claimed when no encoder starts.
- `card_film.rs`, `pull` (not changed but for the name): renames the copied clip onto its own
  name, replacing an earlier pull; removes its part file when the copy fails.
- `voice.rs`, `tidy` (not changed): removes every `.wav` in the player's own folder.

Also:

- If a person moves an interrupted film away and puts one of their own under exactly the same
  name before the next recording takes the stray mark away, theirs is taken for lumap's.
- A crash between claiming the part file and marking it leaves an empty `.recording.mp4` for
  good. It uses up a take number and nothing else.
- On a drive with no locks there is no mark: recording works, and a crash there leaves a film
  that is told of and not finished.
- `File::try_lock` across two handles of one process is taken to refuse on Windows, macOS and
  Linux alike (the session crate's sandbox test relies on the same).
- On Windows `settle` removes the mark while its own handle is open; the standard library opens
  files so that this is allowed. A folder listing taken in that instant may still show it.
- `finish` used to delete a part file whose size could not be read; it now leaves it, and the
  result then says nothing was recorded.
- `recorder::multicam::record_multi_angle_take` writes part files without marks and never
  removes them. Nothing but its own test calls it.
- An older lumap run in the same folder afterwards still tidies by name alone.

## Left on the to-do

- Build it, run the tests, and have it read by someone who did not write it.
- `docs/perform/recording.md`, "Whatever happens, the file plays": after "finishes such leftovers
  into ordinary `.mp4` files", add: "It only touches films it marked as its own (a small
  `.lumap-mark` file beside the film while it is written). One left by lumap 0.16.0 or older has
  no mark: lumap leaves it, names it in the result, and you keep it by taking `.recording` out
  of its name."
- `CHANGELOG.md`, under fixes: "A new recording no longer finishes or deletes films in the
  recordings folder that lumap did not make."

## Second reading

Read 2026-12-22 by someone who did not write it. Read only: nothing was built or run. The design
holds, but the walk through every remove and rename found places where a person's file could still
be lost. They are closed below, with about 110 lines of new logic, so **a third reader should read
`mark.rs`, and `finish`, `free_name`, `tidied` and `settle_marked` in `files.rs`, and `make_temp` in `sound.rs`, before the lane**.

Changed (this supersedes the lines under "Least sure of" on the same functions):

- **A stray mark beside a person's own film.** The mark now also says when its file was made (the
  drive's creation time, `made <ms>` on its second line). `FileMark::fits` compares that with the
  file that is there, within two seconds. One that does not fit, or cannot be told (a drive that
  keeps no such time, a mark cut short), is not touched; it is named in the result if it is named
  like a take. This can only make lumap touch less than before.
- **A mark's name taken by something else.** `put` opened whatever had that name, followed links,
  and wrote over its first bytes. A new mark is now made with `create_new`; an existing one is
  opened only if it is a plain file, and used only if it holds lumap's own words. A link, a folder
  or a person's file is never written to or removed. A mark that cannot be locked is removed only
  if this call made it.
- **`finish` and leftovers never replace a film at the finished name.** The standard library's
  `rename` replaces the target on Windows as well as on Unix, and ffmpeg runs with `-y`. So
  `free_name` first makes the finished file itself, empty, with `create_new`, and only that file is
  written over. If the name is taken the film becomes `<take> (recovered).mp4`; if that is taken
  too, the film stays under its part name with its mark. A link that leads nowhere no longer
  passes for a free name.
- **`lay` never writes over or removes a `.sound.tmp` it did not make.** It makes the file with
  `create_new`, and leaves the film silent, saying why, if the name is taken. One of its own from a
  crash (marked, not held, and fitting its mark) goes first: a beat cut (`montage.rs`, the other
  caller of `lay`) uses the same name every time. The mark is put after the file is made, or it
  could not say when that was.
- A `.sound.tmp` is removed only when its silent film is not empty.
- The sentence for several films said "made it": now "made them".
- New tests: a film at the finished name survives both ways of finishing; a person's film beside a
  stray mark survives and is told of; the mark tells its file from another; something else under a
  mark's name survives; a `.sound.tmp` in the way survives.

Checked and left as it was:

- `File::try_lock` and `TryLockError` are in the standard library since 1.89, `Duration::from_mins`
  and `from_hours` since 1.91; `rust-version` is 1.95. No new dependency, no `cfg`, no `unsafe`.
  No signature used outside `recorder/` changed.
- The lock goes with its handle: on the encoder failing to start, on a panic that unwinds, and
  with the process under `panic = "abort"`. The handle is not inherited by ffmpeg.
- Two handles in one process are relied on: the show's camera's writer and the other cameras'
  tidy the same folder from their own threads. The lock belongs to the open file and not to the
  process on all three systems; `lumap-session`'s `folders.rs` relies on the same.
- Crashes. Between claiming and marking: an empty file is left and not told of. Between finishing
  and removing the mark: a stray mark, taken away by the next recording. While finishing: the part
  file is whole, and the next one makes `(recovered)`, beside a half-made film at the plain name.
- A read-only folder: nothing can be made, so nothing is removed. A name that is not Unicode is
  skipped.
- The sentence is said once for each folder a recording goes into: twice only when a recording
  moves to a second folder that has such films too. It never holds a recording up.
- The writer's test goes through the real `Writer` and compares names and bytes, so it fails if an
  unmarked file is touched. Ages are set with `File::set_modified` (standard library). Only the
  voice test writes outside its own folder: one `.wav` in the shared one, on purpose, removed by
  itself.
- `docs/platforms.json` needs no new row: the lock and the creation time depend on the drive, not
  on the system.

Risks left:

- **Two computers on one network drive** that grants locks per computer only: the minute rule is
  then all that protects a film whose disk stalls, or whose server's clock runs a minute behind.
- Where the drive keeps no creation time (some network drives), a crash leaves a film that is told
  of and not finished. The new tests need that time in the temp folder (ext4, APFS and NTFS have it).
- **Windows, to prove on the rig:** that ffmpeg's `-y` keeps the creation time of the file lumap
  made (it should; if not, interrupted films are told of and never finished), and that closing a
  handle that wrote to a mark does not reset the age the big test gave it (the "Night" film).
- Not touched, outside faults 1 and 5: a card pull still replaces whatever is at
  `<take> - <camera> card.mp4` or `.avi` and at its `.card.tmp`; `montage.rs` replaces an earlier
  beat cut; `multicam::record_multi_angle_take` (called by its own test only) writes with `-y`.

Verdict: needs a third reader, then ready for the proving lane.

## Third reading

Read 2026-12-22 by someone who wrote neither part. Read only: nothing was built or run.

Changed:

- **The writer's big test would have failed on a Mac, and perhaps on Windows.** It made files two
  hours old with `File::set_modified`. A Mac moves the time a file was made back with it, so no
  mark would have fitted its film. On Windows a handle that wrote to a mark may set its time again
  when it closes (the "Night" film). Both are from knowledge of those systems, not tried. The test
  no longer touches the files: `Writer` has a field `today` (the system's clock, `writer.rs`) and
  the test's writers are told it is two hours later. The risk about "Night" above is gone with it.
- **Drives that do not say when a file was made** (some temporary folders in memory). The tests
  that have lumap finish a film fail there at once and say why (`mark::needs_made_times`); they do
  not skip. A new test proves the other half on any drive:
  `recorder::files::tests::a_film_whose_mark_does_not_say_when_it_was_made_is_left_alone`.
- Two to-dos: `a-card-pull-replaces-no-film` and `a-finished-film-is-on-the-disk`.

Walked, and left as it is:

- Between claiming the finished name and writing over it nothing looks again. The rename follows
  at once. ffmpeg opens the file as soon as it has read the start of the part file, usually well
  under a second. Another lumap cannot take the name (`create_new`), and a person's copy finds a
  file there and is asked. A look just before starting ffmpeg would not narrow that.
- The part file goes only after ffmpeg ended well and the film it wrote, by the name it was really
  given, is not empty. A timeout or a bad ending removes only the claimed file and keeps the part.
- lumap ending between the claim and the end of the write leaves an empty or half film at the
  plain name for good. It is never taken for finished: the next recording makes `(recovered)` from
  the part file. If that happens twice, both names are taken and the part file stays, marked, with
  a line in the log only; the recording's result does not name it.
- Every `None` and error of the creation time ends in "does not fit", and that returns before any
  remove, rename or write. `make_temp` then finds the name taken and the film stays silent.
- What is found by listing is looked at with `symlink_metadata` before it is opened, finished or
  removed; a link is refused. `create_new` does not follow one. A link swapped in between the look
  and the act is not guarded against.
- `File::try_lock`, `TryLockError`, `created`, `from_mins`, the error conversions and the changed
  signatures were read against their callers; none is outside `recorder/`.

Ways left in which a person's film is taken for lumap's:

- Windows gives a file the creation time of one of the same name that left the folder less than
  15 seconds before. A film put under an interrupted recording's exact part name that quickly fits
  its mark. So does one copied over the part file itself, on any system.
- What happens then: it is copied into `<take>.mp4` without encoding it again and the part name
  goes. The pictures are kept; a second sound track would not be. It needs lumap's part name and
  a crash first, so it is left.

For the lane, on Windows: if ffmpeg's `-y` did not keep the creation time, no test here would fail,
since the tests use stand-in encoders. Interrupted films would be named and never finished. Only
the hand check with the real ffmpeg shows it. If writing over a file with `std::fs::write` did not
keep it, `a_mark_knows_the_file_it_was_put_for_from_one_put_in_its_place` would fail.

Verdict: ready for the proving lane.
