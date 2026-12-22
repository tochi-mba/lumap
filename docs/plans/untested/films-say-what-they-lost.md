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

## Second reading

2026-12-22, by an agent that did not write it. Read against the source, not built. ffmpeg and ffprobe were run by hand with
the options `check.rs` gives them: a good film gives 1024 bytes, one with its kind overwritten and a text file give none.

Checked:
- Starting ffmpeg: `live_input::background`, `ONLY_FILES` before `-i`, `check_file`, `as_argument`, no shell, stdin closed,
  and `run_with_timeout`, which kills and reaps after 5 s. A path cannot be an option or an address.
- Threads: all of it on `lumap-film-check`. The frame only uses `try_recv`, and gives up after 8 s; the thread then ends at
  its next send. ffmpeg missing or hung is `Unknown`, and the film goes up as before.
- The sound: `add_songs`, then `put_in_songs`, `edit_soundtrack` and `edit`: one undo step, refused in a live show.
- Names, types, borrows, visibility, line counts and rustfmt (edition 2021, the workspace's). Nothing found that would not
  compile.

Fixed:
- `drop_tests.rs`: two tests looked for the card in the frame that puts the film up. egui 0.37 draws a new `Area` invisible in
  its first frame, and what is invisible has no accessibility node, so both would have failed. They settle first.
- `media_dialog_accepts_video_when_ffmpeg_exists` passed without ffmpeg even with `LUMAP_REQUIRE_FFMPEG=1`. It fails now.

About that test: it never asserted that a film goes up unchecked, it only relied on it arriving at once. Waiting is needed
and right, and every assertion it had is kept; "pinned the fault" above says too much.

Doubts:
- `file_drop/films.rs` `look_at_films`: with `Place::Selected` (Add media, paste) the selection is read when the look ends,
  up to 8 s later. Select another surface meanwhile and the film goes there. It used to be read at once.
- `panels/file_sheet.rs` `film_card`: `lab_progress.rs` draws its card at the same place (108 points up), so they can overlap.
- No test runs the app with ffmpeg missing or hung. `look_at` is tested with it missing, `run_with_timeout` with a hung one.
- `docs/design/media.md` changed: `cargo xtask docs` must run, or `check-site-docs` fails.

Must be built before it lands: yes, all of it. README.md puts "anything that runs or fetches a program" in the class that is
never written first, and `check.rs` starts ffmpeg on a file a person dropped. Build it and run its tests with
`LUMAP_REQUIRE_FFMPEG=1` before merging.

Verdict: ready to build.
