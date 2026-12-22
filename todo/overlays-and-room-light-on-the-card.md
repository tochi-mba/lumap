---
id: overlays-and-room-light-on-the-card
title: Calibration overlays, room edges and room effects drawn by the graphics card
status: open
priority: 3
area: render
files: [crates/lumap-render/src/gpu/looks.rs]
depends: [looks-on-the-card-many-lights]
added: 2026-12-22
---
The rest of what the processor paints and the card only enlarges: the calibration overlays (crates/lumap-sources/src/overlay.rs), the light along the room's edges (crates/lumap-sources/src/room_edges.rs) and the room effects (crates/lumap-vision/src/room_fx/). They are not looks: they have no kind, tint or speed, and room effects are drawn from what the camera saw. So measure first which of them is dear enough to be worth a second copy, and leave the others. Split when taken, one of the three a change. overlays.lumap.toml in tests/golden/cases already holds the overlays to their goldens.

Read docs/adr/0018-looks-drawn-by-the-graphics-card.md first: it is the design. SHADERS and MOVED list looks by their kind, which these do not have, so decide first how each is described; then one shader and one parity test for each, as a look has. The processor version is the specification and is not changed. What the processor works out once a frame is sent as numbers, never worked out again in WGSL; angles go through wave().

Done looks like: look_parity green with WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 for everything moved (within one step of 255 everywhere, or a bound of its own written beside its name with the reason, never above a mean of 2); the flash test unchanged and green, and for a room effect its own flash limits held in what the card drew; look_costs run and its numbers in the hand-back, labelled with the adapter; each looked at once at 1920x1080 (one that counts in pixels gets finer there); one CHANGELOG.md line, only once the app draws them this way. A reviewer who did not write it reads the change: it is rendering.

## Docs & ADRs to update

- `docs/adr/0018-looks-drawn-by-the-graphics-card.md` if the design changes on the way; `CHANGELOG.md`. No guide page: a person presses nothing new.
