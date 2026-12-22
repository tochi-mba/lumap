# films-cut-short-say-so

Written 2026-12-22. Not built, no Rust test run.

## Files changed

- `crates/lumap-sources/src/video/whole.rs` (new): asks the file whether it is whole. Small reads, no program started.
- `crates/lumap-sources/src/video/mod.rs`, `probe.rs`, `check.rs`: where a film ended, whether its length is that of its
  pictures, and the file's answer when a film is dropped.
- `crates/lumap-sources/src/lib.rs`, `mend.rs`, `content_thread.rs`, `content_thread_meta.rs`, `source_set_late.rs`:
  `cut_short`, from the film to `SourceSet`. It is not a `buffer_error`: the film plays, so it is not opened again.
- `crates/lumap-app/src/editor/file_drop/films.rs` (the card), `panels/steps/content_drop.rs` (the Library row, with a
  caution sign, now also before the rows that were there), `panels/inspectors.rs`.
- Tests: `video/stopped_tests.rs`, `ui_tests/drop_tests.rs`, and in the files above.
- `docs/design/media.md`, `docs/reference/troubleshooting.md`, `docs/reference/whats-new/0-16.md`, `CHANGELOG.md`, the
  to-do. Site docs not regenerated: run `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-sources --all-features -E 'test(/video::whole/)'` (3 tests, no ffmpeg)
- `LUMAP_REQUIRE_FFMPEG=1 cargo nextest run -p lumap-sources --all-features -E 'test(/cut_off|whole_films/)'` (5 tests, and
  2 of the 3 above)
- `cargo nextest run -p lumap-app --all-features -E 'test(/what_a_film_loses/)'`
- `LUMAP_REQUIRE_FFMPEG=1 cargo nextest run -p lumap-app --all-features -E 'test(/film_whose_file_was_cut_off/)'`

Run by hand with ffmpeg 6.1.1 (the commands, not the Rust): MP4, MOV, MKV, WebM, AVI and FLV cut in half all play to the
cut and end with success; with `-stream_loop -1` none of them ends. Whole films of those kinds, WMV, GIF, uneven frame rates,
trims by copying and long last pictures end within one picture of their own length. An MKV with a longer sound gives the
length of the sound, so that length is not trusted. The walk through a file was tried as a Python script on the MP4, MOV, MKV and WebM ones: it
named the cut ones and no whole one.

## To check by hand in the app

- Copy half of an MP4 made for the web, drop it: the card, then the row in the Library and the line in the inspector.
- Switch *Loop* off and let it play: the line changes to where it ends.
- Copy the whole file over it and press *Restart*: the row goes.
- A live show with such a film: the wall loops or holds, and no message comes.

## To check on the real rig

- Windows: a file can be copied over while its film plays, and *Restart* then finds it.
- Phone films (HEVC, uneven frame rate, trimmed on the phone) stay silent when they do not loop.

## Least sure of

- An MP4 or MOV is called cut off when its pictures' part is longer than the file. A program that writes a wrong length
  there would be named wrongly; none was found.
- A rest, a seek or *Restart* puts the general words back until the film has ended again.
- The margin (a second, or a hundredth of the length) keeps a film silent that lost less than that.
- The Library row's caution sign takes 14 points in a wrapped row; not seen at a narrow width.

## Left on the to-do

Looping films of other kinds, files with no length for their pictures, the phone, and the check before going live.
