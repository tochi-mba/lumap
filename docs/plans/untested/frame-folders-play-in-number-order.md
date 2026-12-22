# frame-folders-play-in-number-order: 2 comes before 10

Written 2026-12-22 by reading. Not compiled, not run.

One part of `media-opens-in-its-true-colours`, which is replaced by ten to-dos in this change.

## Files changed

- `crates/lumap-sources/src/sequence.rs`: `numbered_order`, and `scan_folder` sorts with it. Both
  ways to open a folder (`SequenceSource::open`, `Clip::load_folder`) list it through `scan_folder`.
- `crates/lumap-sources/src/widget/files.rs`: the folder listing of the widgets (the photo frame,
  and a lyrics folder) sorts with the same function. One test there.
- `crates/lumap-sources/src/sequence_tests.rs`: tests.
- `CHANGELOG.md`, the to-dos.

Letters compare as they did (capitals first); only runs of digits compare as numbers. Folders
numbered with leading zeros all of one length play as before.

## Tests written

`cargo nextest run -p lumap-sources --all-features -E 'test(numbers_in_file_names_are_put_in_order_as_numbers) | test(names_that_differ_only_in_leading_zeros_always_come_the_same_way_round) | test(a_folder_of_frames_numbered_without_zeros_plays_in_number_order) | test(photos_numbered_without_zeros_are_listed_in_number_order) | test(any_two_file_names_have_one_order)'`

- `numbers_in_file_names_are_put_in_order_as_numbers`: the order itself. Fails with a plain sort.
- `names_that_differ_only_in_leading_zeros_always_come_the_same_way_round`: the tie. A plain sort
  passes it too; it fails when the tie-break at the end of `numbered_order` is taken out.
- `a_folder_of_frames_numbered_without_zeros_plays_in_number_order`: opens a real folder with
  1, 2, 10, 11 and plays it. Fails with a plain sort.
- `photos_numbered_without_zeros_are_listed_in_number_order`: the widgets' listing. Fails with a
  plain sort.

Then the tests that were there, whose folders have leading zeros, and clippy:

`cargo nextest run -p lumap-sources --all-features -E 'test(/sequence|widget::files/)'`

`cargo clippy -p lumap-sources --all-features --all-targets -- -D warnings`

## To check by hand in the app

- *Add frame folder...* on a folder of pictures named 1 to 12: they play in that order.
- A *Photo frame* widget on the same folder: the same.

## To check on the real rig

- Nothing beyond that.

## Least sure of

- The array of slices of different lengths in the first test: its first entry is written `[..]` so
  that the others follow it.
- That clippy accepts the two `sort_by(|a, b| numbered_order(a, b))` closures: they turn `&PathBuf`
  into `&Path`, so the function's name alone should not compile.
- Names are compared as whole paths. That is right because all files of one listing are in one
  folder.

## Left on the to-do

- The guide's two sentences (`docs/design/media.md`, `docs/design/widgets.md`).
- A dropped folder of photos is still sorted by letters in `crates/lumap-session/src/state/dropped.rs`:
  the to-do `dropped-folder-takes-its-files-in-number-order`.

## Second reading

2026-12-22, by an agent that did not write it. Read, not compiled and not run.

**The order.** It is total. Each step compares one letter or one whole number, a number and a
letter compare by the first digit (all ten digits lie together among the byte values, so every number
stands on the same side of any one letter), and a full tie goes to the plain order of the paths. No
number is parsed, so none is too long. Names are compared by their raw bytes, never through a lossy
conversion, so two names that are not UTF-8 cannot be taken for the same one; no test makes such a
name, since that needs code for one system. The same steps written again in Python agreed with one
fixed order for every pair of 784 short names (all of up to four letters from `0 1 9 a .`, and three
that are not UTF-8), and with the plain order for numbers of one width and for names with none. That
checks the reasoning, not the Rust.

**As a compiler.** `Path` is in scope in the tests through `super::*`. The closures get `&PathBuf`,
which becomes `&Path` when passed to `numbered_order(a: &Path, b: &Path)`; the function's name alone
would not compile, so clippy has no shorter form to ask for. `sequence` is a module of the same crate,
so `pub(crate)` reaches `widget/files.rs`. `many_single_char_names` is allowed in the workspace.

**Fixed.**

- `sequence_tests.rs`, `numbers_in_file_names_are_put_in_order_as_numbers`: the folders now have
  their type written (`[&[&str]; 10]`), so the different lengths certainly compile.
- `sequence_tests.rs`: new test `any_two_file_names_have_one_order` (empty name, `0` and `00`,
  zeros in two places, numbers past `u128`, letters that are not ASCII), added to the command above.
- `CHANGELOG.md`: the line says that saved shows change too.

**What a person sees change.** A saved show names the folder, never one of its pictures. In a
folder that played in the wrong order (numbers of different lengths) the same time or cue now shows
another picture: the right one. That is the fix. A show whose cues were timed by eye to the wrong
order has to be timed again. Folders with zeros in front, all of one length, and folders with no
numbers do not change. Two smaller effects of the same sort:

- Numbers of different lengths anywhere in a name count, so `1.25.png` now comes after `1.5.png`,
  and names made of hex digits change places.
- A lyrics folder uses the first file that matches the song, or the first file when none does. With
  names like `2 ...` and `10 ...` that can now be another file. The changelog does not say this.

**`widget/files.rs`.** Only the sort, two doc comments and one test. The other tests there use `a.png`,
`b.jpg` and the like, whose order is the same.

**Per test, without the change (a plain sort).**

- `numbers_in_file_names_...`: fails (`10.png` before `2.png`). Four of its ten folders pass either
  way: they guard what must not change.
- `names_that_differ_only_in_leading_zeros_...`: passes. It only guards the tie-break: without it the
  sort keeps the order the names came in, and the test gives them in two.
- `any_two_file_names_have_one_order`: fails (`10.png` before `2.png`), and fails without the
  tie-break (`01.png` equal to `1.png`).
- `a_folder_of_frames_...`: fails (plays 1, 10, 11, 2). It opens a real folder.
- `photos_numbered_...`: fails (1, 10, 2). It goes through the loader with a fake disk.

**The ten to-dos.** `todo.py check` passes, every file they name exists, none claims to be finished,
none names a person or a local path. The five that change colours or light on the wall say that the
oracle and the shader change together and that goldens are looked at.

**For the lead.** The ten to-dos send their notes to "the 0.16.1 notes" in `0-16.md`; of the
other to-dos that name a version, 48 say 0.17 and 5 say 0.16.1. One of the two should win. The guide still says the photo frame goes "in name
order"; that is left on the to-do.

Verdict: ready for the lane.
