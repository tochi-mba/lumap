# shelf-films-made-the-same-way

Written 2026-12-22 by reading. Nothing here was compiled or run, and no film has been made.

## Files changed

- `crates/lumap-session/examples/shelf_film/main.rs`, `film.rs`, `wall.rs`, `flash.rs` (new): the film maker.
- `crates/lumap-session/tests/shelf_film.rs` (new), `crates/lumap-session/Cargo.toml` (the example's entry).
- `xtask/src/shelf_film.rs` (new), `xtask/src/main.rs` (two commands), `xtask/src/prints.rs` (the example may print).
- `xtask/Cargo.toml`, `Cargo.lock`: xtask reads `thing.toml` with `toml`, already in the workspace. The lock line was written by hand.
- `docs/design/room-effects.md`, `CHANGELOG.md`.

The commands that make films (ffmpeg with libx264 on the path; a release build):

    cargo xtask shelf-film fireflies plasma --out "$HOME/shelf-films"
    cargo xtask shelf-film <id>        (a thing in shelf/<id>/; writes beside its thing.toml)
    cargo xtask shelf-film --all

They write `<folder>/<id>/poster.jpg`, `clip.mp4` and `film.json`.

## Tests written

    cargo nextest run -p lumap-session --all-features --test shelf_film
    cargo nextest run -p xtask shelf_film

- `a_two_second_film_of_a_room_effect_is_the_size_length_and_weight_it_should_be`
- `what_cannot_be_filmed_is_refused_by_name_and_leaves_no_film`
- `flashes_are_counted_as_the_built_in_looks_are_and_across_the_loop`
- `the_projector_lights_its_wall_and_the_person_shades_it`
- `a_built_in_look_is_filmed_where_out_says`
- xtask: `a_film_that_is_missing_heavy_short_or_older_than_its_thing_is_named`

Also `cargo clippy -p lumap-session -p xtask --all-features --all-targets -- -D warnings`, and
`cargo xtask check-prints`.

## To check by hand in the app

Nothing: it is not in the app. Look at the two films from the first command:

- The room reads as a room: door left, shelves, picture frame, cabinet, lamp right, a person crossing.
- Light that follows an edge (`cargo xtask shelf-film trace --out ...`) lies on the drawn shelves and frame.
- The loop has no jump, and the fade over its last half second does not look like a ghost.
- The show is bright enough beside the lamp, and the person is not ugly up close.

## To check on the real rig

Nothing.

## Least sure of

- How it looks. Every colour, the lamp and the camera were chosen on paper.
- Size: whether a busy effect fits in 1.5 MB before the coarsest setting (crf 37); it fails with a sentence if not.
- Speed: about 3.7 million points a picture on up to four threads. The two-second test may be slow in the test profile.
- The hand-written `Cargo.lock` line for xtask (`toml 0.9.12+spec-1.1.0`).
- Integer variables that index arrays inside `[0, 1, 2].map(|c| ...)` in `wall.rs`, and the closure passed as `&mut dyn FnMut(String)`.
- The pixel places in `the_projector_lights_its_wall_and_the_person_shades_it` were worked out by hand.
- ffmpeg: ffv1 in a `.nut` file, and `nb_read_frames=60` with `duration=2.000` from ffprobe.
- `flash.rs` copies the count in `lumap-sources/src/generator/flash_tests.rs`, which is test-only code. It marks a film; it limits nothing.
- `wall.rs` draws the room of `room_stage::furnished`; the door, floor and lamp around it are its own.
- The `[film]` table in `thing.toml` was agreed with nobody: the Shelf's generator must let it through.

## Left on the to-do

- Every kind but room effects and looks: masks, games and Wall apps (with a recorded run of inputs), widgets, companions. None of them has a made form a `thing.toml` can name yet.
- A made thing's own recipe: only built-in effects and looks can be named, with a colour. `room_stage::Run` takes no speed or tuning.
- The effect does not see the person who walks through, so effects made of shadows (Shadow fill, Shadow monsters, Shadow portals) may show little: `room_stage` needs a scene whose shadow follows that walk. The music is its 120 beats a minute, not an included song.
- `check-shelf-films` is not in `xtask ci`: the gate is never written first. `check-shelf` can call `shelf_film::stale`.
- 'Make its film' in lumap, the visitor's side, and a maker's own second film.
- Whether films are committed: the Shelf's to-do keeps them in `shelf/<id>/`. None are committed here.

## Second reading

Read 2026-12-22 by an agent that did not write it, against the source at 4ad2656. Nothing was compiled
or run through cargo. The two ffmpeg command lines were run by hand on a two-second test pattern with the
container's ffmpeg: both work, the clip is BT.709, and ffprobe says `nb_read_frames=60` and
`duration=2.000000`. No room was drawn and no film was made.

Checked: every import, signature, field and visibility the new files use; the closures and borrows;
features and `required-features`; `rustfmt --check` (clean); `todo.py check` (clean); no shell (every
argument is passed by itself); no new `cfg`, no unsafe, no em dash.

Fixed:

- `crates/lumap-session/tests/shelf_film.rs`, `tools()`: CI's Windows job sets `LUMAP_REQUIRE_FFMPEG=1` with
  the LGPL ffmpeg of `installer/fetch-ffmpeg.ps1`, which has no libx264, so both film tests would have failed
  there. They now skip, saying so, unless `record::Ffmpeg::codec` finds x264. An empty
  `LUMAP_REQUIRE_FFMPEG` counts as unset, as in the other video tests.
- `xtask/src/shelf_film.rs`, the 80,001 bytes of the test: an array that long on the stack is over the limit
  of clippy's `large_stack_arrays` (pedantic). It is a repeated string now.
- `crates/lumap-session/src/room_stage.rs`: `furnished()` holds the room `Stage::new` scans, and `wall.rs`
  calls it instead of repeating the picture frame. The sheet's worry about that copy is gone.
- `film.rs`, `look`: finds a name with `looks::find`, which was there already.
- `docs/design/room-effects.md`: it spoke of the Shelf as if it were there. It now says that it is planned,
  and that the tool needs libx264.

For the lane, before anything else:

- `docs/design/room-effects.md` is in `docs/nav.json` and the made page was not made again: run
  `cargo xtask docs` and commit `site/`, or `check-site-docs` fails.
- `Cargo.lock`: `toml 0.9.12+spec-1.1.0` is the version lumap-app, lumap-core and lumap-session lock,
  written with its version because `toml 1.1.8` is locked too, and it is in order. By reading, `--locked` will
  accept it; no cargo command has confirmed it. Run `cargo metadata --locked --format-version 1` first.

For the lead:

- xtask's `toml` needs a yes. It adds no crate to the build: xtask already depends on lumap-core, which uses
  it. Nothing in xtask parses TOML (`site_docs/version.rs` cuts one line out of `Cargo.toml` as text).
- `flash.rs` copies test-only code, so it cannot call it today. It must become a call into the one limiter of
  `made-things-stay-safe`; the to-do says so. The tests here prove the copy, not that the two agree.
- libx264 is needed, and its absence is only said after every picture is drawn. The app's own choice
  (`record::Codec`) falls back to OpenH264, but by bit rate; a person with only lumap's bundled ffmpeg cannot
  make a film. 'Make its film' in the app will need that fallback.
- Looks painted from a tall photograph (`native_size` in `generator/mod.rs`) ignore the shape they are told, so
  their film stretches them over the whole wall. On the to-do.
- The to-do asks that `check-shelf` fails on an old film: `check-shelf-films` does it, and no gate runs it.
- The entry in `xtask/src/prints.rs` is one file, the one with the `println!`: as small as it can be.

Each test without the change (all need the new files, so what counts is what breaks them):

- `a_two_second_film...`: fails on a wrong size, count, length, weight, version or a film marked as flashing.
  It drives the command's own `run`, with the files on disk; it never runs `cargo xtask shelf-film` itself.
- `what_cannot_be_filmed...`: fails if any refusal is taken away; needs no ffmpeg.
- `flashes_are_counted...`: fails if the count is wrong or the end is not joined to the beginning.
- `the_projector_lights...`: fails if the light, its edge, the person or their way out of the picture is lost.
- `a_built_in_look...`: fails if `--out` or a look's name is not followed.
- xtask `a_film_that_is_missing...`: fails if any one of the checks is taken away. It calls `stale` and `check`,
  not the command line.
- Not tested: that a film which does flash is marked, and that the loop has no jump.

Verdict: `ready for the lane`, with the two steps above first and the lead's yes on `toml`.
