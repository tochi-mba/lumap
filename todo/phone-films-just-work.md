---
id: phone-films-just-work
title: A phone's film plays upright, at its true speed, loops without a gap and opens without stopping the wall
status: open
priority: 1
area: media
files: [crates/lumap-sources/src/video/mod.rs, crates/lumap-render/src/gpu_draw.rs, crates/lumap-render/src/focus/gpu.rs, crates/lumap-sources/src/lib.rs, crates/lumap-sources/src/sequence.rs, crates/lumap-sources/src/clock.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-render/src/gpu.rs, crates/lumap-render/src/software.rs]
depends: []
added: 2026-12-15
---

Checked a second time in the code. It holds the old task phone-photos-upright: a photo's EXIF
direction is read with the image crate's ImageDecoder::orientation and
DynamicImage::apply_orientation, for pictures, photo frames and frame folders alike, the thumbnail
must match, and a test loads one small JPEG for each of the eight directions.

What is wrong: **Films from a phone play at the wrong speed, and upright ones are squashed.**
**What the user meets.** The birthday film runs slow and drifts from the music. An upright film is
pressed flat.

**Evidence.**

- *Speed (tried).* lumap reads the average rate (`video/mod.rs:213`) and counts pictures by it,
  but starts ffmpeg without naming a rate (`:298-311`). ffmpeg then fills uneven films up to their
  nominal rate. A phone-like film (583 pictures, 29.2 a second on average, 19.97 s) gave lumap 599
  pictures. It then lasts 20.5 s: 2.7 % slow, 8 s late after five minutes. A film that changes
  from 30 to 15 a second gave 240 pictures instead of 180, a third too slow. With `fps=<average>`
  before `scale` the counts were exact: 583 and 180.
- *Shape (tried).* ffprobe is not asked about rotation. ffmpeg turns the picture upright by
  itself, as [its manual](https://ffmpeg.org/ffmpeg.html) says it does by default. Then lumap's
  `scale` forces the unturned size. A 360 x 640 upright film came out as 640 x 360.
- *HDR (suspected).* Nothing looks at the film's kind of colour, so HDR phone films are likely
  pale.
- *Height (seen in code).* Only the width is limited (`:20`, `:179`). An upright 4K film becomes
  1920 x 3412: 26 MB a picture, six in the queue.

**Fix.** this task.

What is wrong: **Every loop of a film stops, then loses time.** **What the user meets.** A short
film meant to run for ever hiccups at each end. Two films that started together drift apart.

**Evidence.** At the end, `video/mod.rs:636` calls `restart` (`:497`). It ends ffmpeg on the frame
loop, starts a new one, and holds the last picture until the first new one arrives. Tried: the
first 1080p picture came after 0.6 to 1.2 s on a laptop at full load; it will be quicker when
idle. The clock runs on meanwhile, so the film's first moments are skipped. The film also goes
back to exactly 0 instead of keeping what it overshot: about half a frame lost per loop, some 3 s
an hour for a ten second film (worked out).

**Fix.** this task. With `-stream_loop` the counts were exact and without a gap (90 of 90, and
1,166 of 1,166 for the uneven film).

What is wrong: **Phone photos lie on their side, and big pictures shimmer.** **Evidence (seen in
code).** `Frame::load` uses `image::open`, and no line of the repository reads the photo's
direction (EXIF). There is no size limit: a 48 megapixel photo is 190 MB in memory. Textures have
one size only (`gpu_draw.rs:30`, `mip_level_count: 1`), so a big photo on a small surface sparkles
at its edges when anything moves.

**Fix.** this task.

The plan: Phone films and photos just work.

**What.** Any film or photo plays upright, at its true speed, loops without a seam, and opens
without stopping the wall.

**Why the user would notice.** The films they have are phone films.

**How.** Four small changes:

- *Probe and size.* Ask ffprobe also for `stream_side_data=rotation` and `color_transfer`, with a
  5 s limit, on a thread. Until it answers the surface keeps what it showed. Swap width and height
  at 90 or 270 degrees, then limit the total to 1920 x 1080 dots.
- *Speed and loop.* `-vf fps=<num>/<den>,scale=...` with the probe's exact fraction. Start looping
  films with `-stream_loop -1`, keep one growing picture number, and show `position % length`,
  where length is pictures divided by rate. A jump (`-ss`) together with a loop goes back to the
  film's START (tried: 45 pictures from a 30-picture film started half way), which is what we
  want: the first pass is shorter, then whole ones. End the old ffmpeg on a small thread.
- *Photos.* Read the direction with `ImageDecoder::orientation` and `apply_orientation`, both in
  the `image` 0.25.10 the project already has. Shrink to 4096 on the long side. Decode on a
  thread. Build smaller copies (mipmaps) on the card, as `focus/gpu.rs:411` does. The reference
  renderer must average the same way, so change both together.
- *Sequences.* Keep 64 MB ahead of the playhead instead of 2,000 pictures.

For HDR films, add a tone-map step if the bundled LGPL ffmpeg has one (check its filter list). If
not, say "HDR film: colours may look pale".

**Files.** `crates/lumap-sources/src/{lib,sequence,clock,source_set}.rs`, `video/mod.rs`,
`crates/lumap-render/src/{gpu_draw,gpu,software}.rs`.

**Needs.** Nothing new.

**Risk and fallback.** A film that will not loop cleanly uses today's restart. Goldens with
pictures change when shrinking changes, so the smaller copies are a change of their own.

**Done when.** Tests make the three films I made (uneven rate, turned, 1 s loop) and find: count
equals rate times length; 360 x 640 stays upright; three loops give three times the pictures. A
JPEG with direction 6 is upright. Visible: an upright phone film fills an upright surface at the
right speed.

**Size:** medium. **Value:** 5. **Sure:** 5.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-phone-films-just-work.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
