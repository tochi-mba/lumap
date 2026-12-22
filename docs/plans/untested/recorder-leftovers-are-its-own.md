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
