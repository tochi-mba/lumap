---
id: hdr-films-at-their-full-light
title: HDR films are as bright as ordinary ones, not half
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/video/mod.rs]
depends: [films-with-no-colour-tags-look-right]
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** HDR films are mapped down already when ffmpeg has `zscale` and `tonemap` (`build_filter_chain`: `npl=100`, `hable`, `desat=0`), and lumap warns when it has not. The audit found the result at about half the light it should have. The filter is there; its numbers are the suspect.

**Before starting.** Waits on the owner for one thing (D13): the original to-do's work, written and never compiled, is on the unpushed branch `todo/media-colours` at 578a50a2 on the owner's PC. Use it if it has been pushed. Its numbers came from an audit that is not in the repository: measure the fault again with a made-up file first, and if it is not there, say so and close this.

**How it is built.** This changes pixels on the wall, so it is built, tested and read by a second agent before it lands, never written first. The software oracle and the GPU are changed together if anything in the renderer changes; when the colours are turned while the file is decoded, both get the same picture and `gpu_matches_software_oracle` stays as it is. Look at every golden that changes before accepting it, and at a render of the file beside the same file in another program.

**Done looks like.** A made-up PQ film and an HLG film with a grey ramp are measured first and the figures written here. Then diffuse white (203 nits, ITU-R BT.2408) lands near the white of an ordinary film, highlights roll off instead of clipping, and a dark step stays dark. The test holds those levels with the real ffmpeg and passes over, saying so, a build without `zscale`. Brighter highlights must stay under the flash limit and the white cap: check that they do. A 1080p HDR film still plays without missed pictures.

**UI/UX.** Nothing to press. The tile's hover may say "HDR, mapped down".

## Docs & ADRs to update

- `docs/design/media.md`.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
