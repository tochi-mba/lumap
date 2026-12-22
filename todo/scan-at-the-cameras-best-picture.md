---
id: scan-at-the-cameras-best-picture
title: Scans use the biggest clean picture the camera can give
status: open
priority: 2
area: scan
files: [crates/lumap-sources/src/live_input/camera/mod.rs, crates/lumap-sources/src/live_input/camera/ffmpeg.rs, crates/lumap-sources/src/live_input/camera/parse.rs, crates/lumap-session/src/camera.rs, .claude/skills/lumap-show/references/fitting.md]
depends: []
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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-sources/src/live_input/camera/` (`mod.rs`, `ffmpeg.rs`, `parse.rs`, `fake.rs`) and `crates/lumap-session/src/camera.rs` exist as named.

## UI/UX

- No new button. lumap tries the larger picture by itself when a camera is first used, before any scan, while the Camera card (Rig) shows the picture. It takes about 5 s. The card says "Trying this camera's sharper picture..." and then one of: "Using 1920 x 1080." or "Staying at 1280 x 720: the larger picture stalled." or "Staying at 1280 x 720: the larger one is not sharper."
- The numbers are there for an expert (the size, frames a second) in the card's details; the plain line is enough for everybody else.
- The picture may shift when the camera reopens. That is why it is settled before the first photo. If a scan exists at the other size, say so before changing: "Your scan was taken at 1280 x 720. lumap keeps that size for this show." and do not switch under a show that has a scan.
- A way back for a camera that misbehaves later: the camera's menu gets *Use the smaller picture* (and *Try the sharper picture again*), with accessible names; the choice is remembered per camera.
- Never during a live show, a scan or a recording: the camera is not reopened then. The recorder takes the hub's one stream, so check the film's size and frame rate still hold (`crates/lumap-sources/src/recorder/`).
- Guide: `docs/rig/camera.md` and `docs/rig/scan.md`. CHANGELOG under Changed.

## Test that drives the real way in

Besides the fake-camera tests in the task: a UI test on the Camera card sees the "Using 1920 x 1080." line with a fake camera that offers both, and the "stalled" line with one that freezes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-scan-at-the-cameras-best-picture.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
