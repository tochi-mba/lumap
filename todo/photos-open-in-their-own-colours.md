---
id: photos-open-in-their-own-colours
title: Photos with their own colour description (iPhone's Display P3) show the right colours
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/sequence.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** `decode` in `sequence.rs` never reads a picture's colour profile (no use of one in the workspace): the numbers of a Display P3 photo are shown as if they were sRGB, so its colours come out too dull.

**Before starting.** Waits on the owner for one thing (D13): the original to-do's work, written and never compiled, is on the unpushed branch `todo/media-colours` at 578a50a2 on the owner's PC. Use it if it has been pushed. Its numbers came from an audit that is not in the repository: measure the fault again with a made-up file first, and if it is not there, say so and close this.

**How it is built.** This changes pixels on the wall, so it is built, tested and read by a second agent before it lands, never written first. The software oracle and the GPU are changed together if anything in the renderer changes; when the colours are turned while the file is decoded, both get the same picture and `gpu_matches_software_oracle` stays as it is. Look at every golden that changes before accepting it, and at a render of the file beside the same file in another program.

**Done looks like.** The profile in a JPEG or PNG is read and the picture turned to sRGB once, off the frame loop. A made-up P3 photo's red comes out within a few levels of the right sRGB red, through the way a person adds a photo. A picture with no profile, or an sRGB one, keeps every byte. A broken or unknown profile is ignored and never stops the photo. Say what a 48 megapixel photo costs in time and memory. No new dependency without the lead's yes: Display P3 to sRGB is one matrix and the known curve.

**UI/UX.** Nothing to press: the colours are right. The tile's hover may name what was read ("Display P3").

## Docs & ADRs to update

- `docs/design/media.md`.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
