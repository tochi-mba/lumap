---
id: films-with-no-colour-tags-look-right
title: Films that do not say their colours are not shown with the wrong ones
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/video/mod.rs, crates/lumap-sources/src/video/probe.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** `build_filter_chain` in `video/mod.rs` gives an ordinary film `scale=w:h` and nothing on its colour matrix. For a film with no tags ffmpeg then takes the matrix of old standard definition video (BT.601; known of ffmpeg, not tried here), while an HD film without tags is nearly always BT.709: greens and reds shift.

**Before starting.** Waits on the owner for one thing (D13): the original to-do's work, written and never compiled, is on the unpushed branch `todo/media-colours` at 578a50a2 on the owner's PC. Use it if it has been pushed. Its numbers came from an audit that is not in the repository: measure the fault again with a made-up file first, and if it is not there, say so and close this.

**How it is built.** This changes pixels on the wall, so it is built, tested and read by a second agent before it lands, never written first. The software oracle and the GPU are changed together if anything in the renderer changes; when the colours are turned while the file is decoded, both get the same picture and `gpu_matches_software_oracle` stays as it is. Look at every golden that changes before accepting it, and at a render of the file beside the same file in another program.

**Done looks like.** A film that names its matrix keeps it. One that does not is read as BT.709 from 720 lines up and as BT.601 below, the usual rule; the threshold says so in a comment. Tests with the real ffmpeg (`LUMAP_REQUIRE_FFMPEG=1`) make an untagged and a tagged HD film of known colours and find the same colours in both, within a few levels, and an untagged small film unchanged. A 1080p film still plays without missed pictures.

**UI/UX.** Nothing to press and nothing to read.

## Docs & ADRs to update

- `docs/design/media.md`, if it says anything of a film's colours.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
