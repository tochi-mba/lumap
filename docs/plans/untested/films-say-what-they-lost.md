# films-say-what-they-lost

Written 2026-12-22. Not built, no Rust test run.

## Files changed

- `crates/lumap-sources/src/video/check.rs` (new), `video/mod.rs` (the `mod` line): what a film loses.
- `crates/lumap-app/src/editor/file_drop/films.rs` (new), `file_drop.rs`: files wait until their films were looked at.
- `crates/lumap-app/src/editor/panels/file_sheet.rs`: the card, and the sentences in the question about several files.
- `crates/lumap-app/src/editor/ui_tests/drop_tests.rs`, `show_tests.rs`.
- `docs/design/media.md`, `CHANGELOG.md`, the to-do. Site docs not regenerated: run `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-sources --all-features -E 'test(/video::check/)'` (4 tests)
- `cargo nextest run -p lumap-app --all-features -E 'test(/film_loses|film_with_sound|4k_film|film_lumap_cannot_read|question_about_several/)'` (5 tests)
- Changed: `media_dialog_accepts_video_when_ffmpeg_exists` waits for the film. It pinned that a film goes up
  unchecked in the same frame, which is the fault this to-do names.
  `cargo nextest run -p lumap-app --all-features -E 'test(/media_dialog_accepts_video/)'`

All but two need ffmpeg: set `LUMAP_REQUIRE_FFMPEG=1`, or they pass without testing anything.

Run by hand with ffmpeg 6.1.1 (the commands, not the Rust): a film with its kind overwritten gives ffprobe a size and no
picture from ffmpeg, a 3840x2160 film and a film with sound give a picture, a text file gives none.

## To check by hand in the app

- Drop a phone film with sound on a surface: the card, then its button, then the song in Perform > Music.
- The card with messages under it, at a narrow window, and with three or more films.
- Drop a film from a slow drive: "Looking at ..." after a second.
- Undo after a drop: the card goes with the film.

## To check on the real rig

- Windows: the bundled ffmpeg reads ordinary phone films (H.264, HEVC) and none is left out wrongly.
- No console window appears while a film is looked at.

## Least sure of

- The time a check adds: up to four program starts a film, one after another for several films. Not measured on Windows.
- `Memory::area_rect` for the toasts' area is the place it had last; the card may sit one frame off when they come or go.
- A film refused while another reason is still on screen replaces that reason.
- A film ffmpeg needs over 5 s to get a first picture from counts as unknown and goes up without a word.
- Whether the show's music plays the sound of every container ffmpeg reads (the feed decodes with `-vn`; read, not run).

## Left on the to-do

Convert, in step, Relink, and the old words for films already in a show.
