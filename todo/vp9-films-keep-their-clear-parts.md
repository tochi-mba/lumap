---
id: vp9-films-keep-their-clear-parts
title: A VP9 or VP8 film with clear parts stays clear there
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/video/mod.rs, crates/lumap-sources/src/video/probe.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** `Decoder::spawn` in `video/mod.rs` lets ffmpeg choose the decoder. Its own VP9 and VP8 decoders leave out the clear part of a WebM (its alpha); `libvpx-vp9` and `libvpx` read it (known of ffmpeg, not tried here). The film is drawn as a full rectangle.

**Before starting.** Waits on the owner for one thing (D13): the original to-do's work, written and never compiled, is on the unpushed branch `todo/media-colours` at 578a50a2 on the owner's PC. Use it if it has been pushed. Its numbers came from an audit that is not in the repository: measure the fault again with a made-up file first, and if it is not there, say so and close this.

**How it is built.** This changes pixels on the wall, so it is built, tested and read by a second agent before it lands, never written first. The software oracle and the GPU are changed together if anything in the renderer changes; when the colours are turned while the file is decoded, both get the same picture and `gpu_matches_software_oracle` stays as it is. Look at every golden that changes before accepting it, and at a render of the file beside the same file in another program.

**Done looks like.** ffprobe is asked for the stream's `alpha_mode` tag and codec. Only such a film is given the libvpx decoder, before `-i`, and only when this ffmpeg has it; the ffmpeg lumap bundles (`installer/fetch-ffmpeg.ps1`) is checked for it. Every other film keeps today's decoder. A test makes a small VP9 WebM with a clear corner and finds the corner clear on a surface and the rest solid.

**UI/UX.** Nothing to press. Where the ffmpeg cannot read the clear parts, the film's row says so in one plain sentence, on the computer only.

## Docs & ADRs to update

- `docs/design/media.md`: which films may have clear parts.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
