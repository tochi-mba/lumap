---
id: dark-photos-leave-no-grey-rectangle
title: A dark photo does not show as a grey rectangle on the wall
status: open
priority: 3
area: render
files: [crates/lumap-render/src/software.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is claimed.** A dark photo shows the projector's grey rectangle round it. No other to-do has this: `dark-parts-you-can-see` lifts dark parts so that they can be seen, and must not work against this one.

**What to find out first.** Which grey it is. Light the projector gives for true black is there with or without the photo, and nothing in lumap can take it away: then this is a sentence in the guide (a darker room, the projector's own black setting). Near-black in the photo itself (a camera's noise, a film's black bars) is something lumap can fade to true black towards the photo's edge. Render a dark photo with `lumap render`, read the levels, and write them here.

**Before starting.** Waits on the owner for one thing (D13): the original to-do's work, written and never compiled, is on the unpushed branch `todo/media-colours` at 578a50a2 on the owner's PC. Use it if it has been pushed. Its numbers came from an audit that is not in the repository: measure the fault again with a made-up file first, and if it is not there, say so and close this.

**How it is built.** This changes pixels on the wall, so it is built, tested and read by a second agent before it lands, never written first. The software oracle and the GPU are changed together if anything in the renderer changes; when the colours are turned while the file is decoded, both get the same picture and `gpu_matches_software_oracle` stays as it is. Look at every golden that changes before accepting it, and at a render of the file beside the same file in another program.

**Done looks like.** Either the guide's sentence and this closed, or an edge that ends in true black with a test on the levels, a parameter address, and off for shows that already exist.

**UI/UX.** To be said once the cause is known.

## Docs & ADRs to update

- `docs/design/media.md` or `docs/reference/troubleshooting.md`.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
