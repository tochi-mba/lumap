# media-opens-in-its-true-colours: films in their true colours, and a folder's frames by number

The film part of the to-do and the order of a frame folder. Photos are left. Nothing here was
built or run. What ffmpeg does with these command lines was run, by hand, with ffmpeg 6.1.1.

What was wrong, measured (a red of 200, 40, 40 in; what came out):

| Film | Before | With this change |
|---|---|---|
| HD without colour tags | 185, 23, 41 | 199, 39, 40 |
| HDR (PQ), fully tagged | 164, 33, 33 | 200, 40, 40 |
| HDR that names no primaries | no picture at all: zscale refuses it | 200, 40, 40 |
| HDR white (203 nits), 1000 nit film | 194 (half the light) | 229 (libplacebo, what mpv uses: 250; 225 for a 4000 nit film) |
| VP9 and VP8 with a clear half | solid | clear |

Tagged BT.709 and BT.601, full range and MJPEG films were already right and are read as before.

Cost: the option for untagged HD films took 2.88 to 2.99 s of processor time against 2.82 to
2.88 s for 300 pictures of 1080p. A tagged film's command line is the same as before. HDR got
quicker (8.4 to 9.1 s against 9.6 to 13.2 s for 120 pictures of 1080p on a busy 4-core machine),
which is still too slow there for 30 a second: to-do `hdr-films-in-step-on-a-slow-computer`.

## Files changed

- `crates/lumap-sources/src/video/probe.rs`: `unsaid_matrix`, `clear_decoder`, `Tools::has_decoder`
- `crates/lumap-sources/src/video/mod.rs`: the filter chain, the decoder choice, the sentences
- `crates/lumap-sources/src/{lib,mend,source_set_sync,content_thread,content_thread_meta}.rs`:
  `picture_note` on its way to the editor. `forget_source` moved from `content_thread.rs` (which
  was at 1000 lines) to `content_thread_meta.rs`, with one line added
- `crates/lumap-sources/src/sequence.rs`: frames in the order of their numbers
- `crates/lumap-app/src/editor/panels/source_settings.rs`: the sentence under the film's file
- tests: `video/colour_tests.rs` (new), `video/tests.rs`, `sequence_tests.rs`,
  `ui_tests/content_tests.rs`
- `docs/design/media.md`, `docs/reference/troubleshooting.md`, `CHANGELOG.md`, `todo/`

`VideoSource::warning()` is gone: nothing outside its tests read it. `picture_note` replaces it,
and the two test lines that read it, and the two on the filter list, call the new names.

## Tests written (name, and the exact command that runs them)

`LUMAP_REQUIRE_FFMPEG=1 cargo nextest run -p lumap-sources --all-features -E 'test(/video::|sequence|mend|content_thread/)'`

- `a_film_that_does_not_say_its_colours_looks_as_in_a_player`: without the change the three
  untagged HD films are 15 or more out (4 is allowed)
- `an_hdr_film_keeps_its_light_and_colours_and_says_it_was_brought_down`: 164 for 200 before, and
  no picture for the film that names no primaries
- `a_webm_film_keeps_its_see_through_parts`: the clear half was 255
- `a_film_whose_see_through_parts_cannot_be_read_plays_and_says_so` (unix, a stand-in ffmpeg)
- `an_ordinary_film_is_decoded_as_before`: guards the cost; its filter line passes without the
  change too
- `frames_play_in_the_order_of_their_numbers`: 1, 10, 100, 11, 2, 9 before

`LUMAP_REQUIRE_FFMPEG=1 cargo nextest run -p lumap-app --all-features -E 'test(an_hdr_films_settings_say_how_it_is_shown)'`

Then `cargo xtask docs` (the pages under `site/docs` were not made again) and clippy on both crates.

## To check by hand in the app

- Add an HDR film from a phone: its settings say *HDR film: its brightest parts are brought down
  to what a projector can show* under the file's name.
- Play the same HD film without colour tags in lumap and in VLC, side by side.

## To check on the real rig

- An HDR phone film at 1080p, 30 a second, for a minute: does it stay in step?
- A WebM film with see-through parts over a lit surface: no dark or light edge round it.

## Least sure of

- Run here: every number above, and the four turned HEVC HDR films, an odd size and a variable
  rate, through these filters. Not run: any Rust; ffmpeg 8.1, which the installer ships. Its
  files (the pinned zip, checksum matched) were read and name `zscale`, `tonemap`, `mobius`,
  `in_color_matrix` and `libvpx-vp9`, so no fallback should be met on Windows. It has no x264 or
  x265; the tests write FFV1. ffmpeg 8 handles colour range between filters differently, which is
  why the last `zscale` now says full range (`r=pc`), the only range RGB has.
- What counts as larger than a DVD (1280 wide, or more than 576 high) is the rule as I know it
  from mpv and VLC. No player was run here to confirm it.
- `HDR_PEAK` is fixed at 1000 nits. A cinema film graded to 4000 loses detail above 1000; taking
  the film's own number darkened the whole picture (white at 178).
- HDR white is 229, not 255: room is kept for what is brighter.
- `-filters` is now asked twice (once per name) the first time an HDR film opens, on the probe
  thread.
- macOS CI: a Homebrew ffmpeg may have no zscale. The HDR test then checks the sentence only.
- `ALPHA_MODE` in capitals is a guess at other writers; ffmpeg writes `alpha_mode`.
- Compile risks: the coercions to `&[&str]` in `colour_tests.rs`.
- D13: the same to-do has work on an unpushed branch on the owner's PC, which nobody could read
  from here. `probe.rs` and `mod.rs` will conflict with it.

## Left on the to-do

Photos in Display P3, the half-copied photo, the grey rectangle, HEIC and WebP by name, and wide
colour films that are not HDR.
