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

## Second reading 2026-12-22

Read by someone who wrote none of it: all 20 files of `git diff e92a7634 0545ff5b`. No cargo was run. Line numbers are
those of 0545ff5b. The byte walk of `whole.rs` and the sum in `ended_early` were copied into a Python script and run
with ffmpeg 6.1.1 on about 70 films made for it. That is a model of the Rust, not the Rust.

**Verdict: READY TO BUILD**, with `read-films.patch` applied first (two fixes, 86 lines).

### Fixed in the patch

1. **A good film was called cut off.** An MPEG file joined from two recordings has a jump in its times. ffprobe then
   counts its length from the first time to the last. A 10 second `.mpg` gave "length 1004 s", and `ended_early`
   (`video/mod.rs:210-227`) would say "This film ends at 0:10 of 16:44: the file looks cut off". lumap opens `.mpg` and
   `.mpeg` (`lumap-session/src/state/mod.rs:137`). MPEG files write no length, so theirs is no longer trusted
   (`probe.rs`, `extract_duration`, with a test). Little is lost: a cut MPEG file only counts up to the cut anyway.
2. **The sentence was built again at every frame** while a film that does not loop stands at its end
   (`video/mod.rs:700`). It is now built once per start.

### 1. What a person sees

- On the card as the film goes up (`file_drop/films.rs:89`): "The file of "x" looks cut off, so the film ends too soon.
  Copy it again."
- In the Library: a row with a caution sign and *Relink file...* (`content_drop.rs:560-576`), and the tile's hint
  (`:463`). In the inspector: `inspectors.rs:329`.
- After a film that does not loop has ended: "This film ends at 0:02 of 0:04: the file looks cut off. Copy it again."
- On the wall: nothing. The text goes `FrameSource::cut_short` -> `SourceSet::cut_short` -> three editor panels, and no
  renderer reads it. On the phone, in the go-live check and in `lumap render`: nothing (on the to-do).
- Plain, and true for a copy or a download. Not always true in these cases:
  - **A film added while its copy is still running.** It is short at that moment, so it is named, rightly. A looping
    film keeps the same decoder, so the words stay after the copy has finished, until *Restart*, a seek, a rest or a
    reopen (`video/mod.rs:671-676` is the only place that asks). `docs/design/media.md` says of films in trouble that a
    finished copy is found by itself; this one is not. Needs a small design (look at the length again now and then, on
    a thread): **not made, add it to the to-do**.
  - **A crashed recording of another program.** "Copy it again" does not help there; see 2.
  - **A file that lost only its tail** (the index of an MKV, or the last sound): "the film ends too soon" is said
    although every picture is there. Seen with 20 bytes taken off an MKV and a WebM. The file really is cut.
- A card pulled out is a missing file or a failed film, which was said before. A crashed MP4 or MOV with its index at
  the end does not open at all: also as before.

### 2. Can it be wrong about a whole file?

Modelled with real files. "Named" means the walk or the end sum called it cut off.

| File | Named? |
|---|---|
| lumap's own recording (`record/mod.rs:210`), whole and made tidy | no |
| lumap's own recording cut at 160 places (80 with B-frames, 80 without) | no: a piece is one second, the margin is one second |
| MKV and WebM with unknown size (pipe, `-live 1`), whole or cut | no: size `None` at `whole.rs:81`, then `mp4()` sees no known part |
| MKV and AVI whose ffmpeg was killed | no |
| MOV with the index at the end; web MP4; WMV; AVI; TS | no |
| trimmed by copying, slides of 5 s, a long last picture, uneven frame rate, late start, longer sound | no |
| `.mpg` or `.ts` joined with a jump in its times | **yes, before the patch** |
| MP4 in pieces of 2 s and more (other programs), cut, played once | yes in 8 of 10: "ends at 0:18 of 0:20" |

- The last row: `whole.rs` does not judge pieces, but `ended_early` does, because ffprobe counts the whole last piece.
  The film does end there. The wrong parts are "Copy it again", and the to-do's line that a recording in pieces "gives
  the length that is left". Correct that line; whether to be silent for pieces is for the owner of the change.
- Larger than 4 GB: size 1 with 64 bits is read (`whole.rs:52`). An old 32-bit size that wrapped around leads to bytes
  that are no known part: silent. By reading only.
- Being written by ffmpeg: `mdat` has size 0 or there are pieces: silent. Being copied: see 1.
- **A cut file called whole:** pieces, unknown sizes, AVI, FLV and WMV that loop, a file of full size with an empty rest
  that loops, more than 64 parts, a cut exactly between two parts, loss under a second or a hundredth when only the end
  sum can tell. All silent, so no worse than today.
- **Reads:** 256 bytes, then at most 64 times 16 bytes. There is no time limit. Never on the draw or content thread:
  `lumap-video` when a decoder starts (`video/mod.rs:156`) and `lumap-film-check` for the card. Once per start, seek,
  jump, long rest and *Restart*, not per poll. On a drive that hangs, the first picture waits for this read as well as
  for ffmpeg's own; "so it holds up no picture" (`:155`) is true only of a drive that answers.

### 3. Malformed input: no panic, no endless loop, no allocation from the file

- `whole.rs:41` and `:63`: `at + 8`, `at + size` are `saturating_add`. A size of 2^63 or 2^64-1 gives `end > length`.
- `:60`: a size under 8 (0 too) ends the walk, so `at` always grows. A 64-bit size of 8 to 15 is nonsense that is
  accepted; it still goes forward. At most 64 rounds. No nesting is followed.
- `:77`: `digits + size` is `checked_add` after `usize::try_from`; then `get`, so past the end is `None`.
- `:80`: `start.len() - segment.len() + digits`: `segment` is a tail of `start`, at most 256. `:81`: `checked_add`.
- `:87-96`: `digits` is 1 to 8, so `7 * digits` is at most 56 and the shifts are safe.
- The only buffer is `take(256)`. A read that fails is "not cut off" (`:34`).

### 4. and 5. What plays, and a live show

Nothing plays differently. `broke()` was `ended && failed`; its one caller is already inside `d.ended`, so
`ended_well() == Some(false)` is the same test in the same order. `cut_short` never sets `error`, so `Mending` does not
open the film again and the show does not wait. No dialog. `trouble` is untouched, so the live message for the operator
does not come either. New work per frame: one `Option<String>` cloned per film into the mirror, as for `error_map`.

### 6. The tests

- All use real small files: `whole.rs` writes bytes by hand, the others have ffmpeg make a film and cut the bytes. Each
  "cut" test fails without the change (the method or the field is not there; with an empty one the words are missing).
- By the model the numbers hold on 6.1.1: 2.4 s of 4 s for both the cut and the unfilled film ("0:02 of 0:04"), the
  200 bytes in `check.rs`, 60 % of the 1 s film in `drop_tests.rs`.
- The "says nothing" tests would also pass with the feature off; they guard, they do not prove. They skip without ffmpeg:
  set `LUMAP_REQUIRE_FFMPEG=1`.
- No existing test was weakened.
- Not tested, most important first:
  1. A file still being copied: named while short, and the words gone once it is whole.
  2. lumap's own recording made with `encode_args` and cut: stays silent. The one-second piece against the one-second
     margin (`mod.rs:41`) is exact, so a change of `KEY_SECONDS` breaks it without a sound.
  3. A real joined `.mpg` played to its end (the patch tests only the parsing).
  4. An MP4 in longer pieces from another program, cut.
  5. A real MKV or WebM from ffmpeg cut in half (only bytes by hand today).
  6. A seek or a rest after the end: the exact words go back to the general ones and return.

### 7. Compiling, by reading

Every name, import, field and visibility was looked up and exists. `rustfmt --check` is clean with the patch. No em dash,
no stray print. `cfg(unix)` stands only in tests that had it. `VideoInfo` is built nowhere else, and every
`Checked::Plays` has the new field. All files are under 1000 lines (`content_thread.rs` 963, `video/mod.rs` 873 with the
patch). The new functions and `frame` are under clippy's 100 lines. `field_reassign_with_default` is allowed at the top
of `video/tests.rs`, which holds `stopped_tests.rs`.

### For the builder

Run first:

- `cargo clippy -p lumap-sources -p lumap-app --all-targets --all-features -- -D warnings`
- `LUMAP_REQUIRE_FFMPEG=1 cargo nextest run -p lumap-sources --all-features -E 'test(/video::/)'`
- `LUMAP_REQUIRE_FFMPEG=1 cargo nextest run -p lumap-app --all-features -E 'test(/what_a_film_loses|film_whose_file_was_cut_off/)'`
- `cargo xtask docs`, then commit `site/docs`: `xtask ci` fails without it.

Most likely to fail:

1. `whole.rs:48`, `PARTS.contains(&kind.as_slice())` (lifetime of a local slice against a constant; it should pass).
2. `drop_tests.rs:398-415`: the exact labels of the row and of the inspector, and `design_library` after a drop.
3. `stopped_tests.rs`, `unfilled.mov`: it needs ffmpeg to end with success after a run of broken pictures. Seen on 6.1.1
   only. The installer ships 8.1.3, where the ending code was not tried; if it fails there, the film is "stopped in the
   middle", as today, and not cut off.

Also: 0.16.0 is out since 2026-12-17 and the to-do names the 0.17 notes, but the line went into `whats-new/0-16.md`.
Other unreleased work is there too, so this is for the crew to settle.
