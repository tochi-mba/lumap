---
id: depth-averages-from-the-middle-of-a-pixel
title: The depth of a room is worked out from the middle of each camera pixel, not its corner
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/depth.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `invert_corr_to_projector` in `depth.rs` averages camera places as `cx` and `cy`. Other code in the same file takes the middle of a pixel (`+ 0.5`). `triangulate_two_camera_room` uses the averages, so every ray may start half a camera pixel up and to the left. Read the whole path first: if the camera pose is fitted in corner terms too, the two cancel and only a comment is needed.

**What a person meets.** Nothing they can name: depth is off by a hair, most with a low-resolution camera or two cameras close together.

**Done looks like.** One rule for what a pixel's place means, written in one sentence at the top of `depth.rs`. A test with a drawn room (`testroom`) and two known cameras gets the wall's distance back with no lean to one side; it fails before the change. `scan-bench` numbers before and after go in the change.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- None for users; `docs/rig/scan-details.md` only if it states an accuracy that changes.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
