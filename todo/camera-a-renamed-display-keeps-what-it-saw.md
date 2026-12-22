---
id: camera-a-renamed-display-keeps-what-it-saw
title: What a camera was found to see survives a display that only changed its name
status: open
priority: 3
area: camera
files: [crates/lumap-session/src/sighting.rs, crates/lumap-core/src/project/output.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `shown_on` in `sighting.rs` is the output's size and its whole `Placement`, which holds the monitor's name as Windows gives it (such as `DISPLAY2`). Windows may number displays anew after a restart or a new cable. `kept_sighting` then finds a difference and the answer no longer counts.

**What a person meets.** After a restart the camera card says it has not been checked, though nothing in the room moved, and the check has to run on the wall again.

**Done looks like.** Only what changes the picture on the wall counts: size, and place if it matters. A display that has another name and is otherwise the same keeps its answer. Old kept files are read without a warning. Tests keep an answer, change the monitor's name, and still find it; another size drops it.

**UI/UX.** No new control. When an answer really is dropped, the card keeps saying that it has not been checked. The phone does not change. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/rig/camera-check.md`.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, crew4-camera-a-renamed-display-keeps-what-it-saw): Written 2026-12-22, not built or run: see docs/plans/untested/camera-a-renamed-display-keeps-what-it-saw.md
