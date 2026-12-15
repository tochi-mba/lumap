---
id: scan-at-the-cameras-best-picture
title: Scans use the biggest clean picture the camera can give
status: open
priority: 2
area: scan
files: [crates/lumap-sources/src/live_input/camera/mod.rs, crates/lumap-sources/src/live_input/camera/ffmpeg.rs, crates/lumap-sources/src/live_input/camera/parse.rs, crates/lumap-session/src/camera.rs, .claude/skills/lumap-show/references/fitting.md]
depends: [one-camera-desk]
added: 2026-12-15
---
The plan: The camera's best picture.

What: Ask each camera which sizes it offers, use the largest that streams steadily, and prove with
stripes that it really is sharper.
Why: lumap always asks for 1280x720, so a 1080p camera is used at under half its pixels. At
1920x1080 one camera pixel is about 2 projector pixels instead of 3: every edge in every later
stage is 1.5 times finer, for free. If the stream itself is 720p, as a PCWorld test of Windows'
own phone camera found (read second-hand,
[here](https://www.businessghana.com/site/news/Technology/316196/Windows-11-to-let-you-use-your-phone-as-a-webcam)),
the check says so and nothing changes.
How: List the modes (ffmpeg `-list_options true` on Windows; a first frame of unknown size
elsewhere). Try the largest up to 1920x1080 at 10 frames a second or more. Watch it for 3 s:
steady frames, no gap over 1 s. Then compare how much contrast an 8 px stripe patch keeps per
projector pixel at both sizes, and keep the larger only if it is at least 10 % better. Raise
`-rtbufsize` (16M holds only a few 1080p frames). Stamp each frame with its arrival time in
`Slot`. Remember the choice per camera.
Files: `crates/lumap-sources/src/live_input/camera/mod.rs`, `ffmpeg.rs`, `parse.rs`, `fake.rs`;
`crates/lumap-session/src/camera.rs`.
Needs: the constants in camera pixels in later stages must scale with the width (see the note to
other stages).
Risk and fallback: a larger stream may lag or freeze more over Wi-Fi: any gap over 1 s falls back
to 1280x720. Reopening can shift the view (up to 100 px seen, `fitting.md`), so the size is
settled **before** the first photo and never changed within a scan, and alignment against an older
scan at another size must rescale.
Done when: a fake camera offering both sizes is opened at 1920x1080, and one that stalls there
ends at 1280x720. On the wall: `scan.toml` says 1920x1080 on a 1080p webcam and the 8 px stripes
keep more contrast than before.
Size: small. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
