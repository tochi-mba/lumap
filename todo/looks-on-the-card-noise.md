---
id: looks-on-the-card-noise
title: Graphics-card looks: the seven drawn from noise
status: open
priority: 2
area: render
files: [crates/lumap-render/src/gpu/looks.rs, crates/lumap-render/tests/look_parity.rs, crates/lumap-sources/src/generator/lattice.rs]
depends: [looks-drawn-by-the-graphics-card, looks-on-the-card-one-rule-a-pixel]
added: 2026-12-22
---
Move Noise (generator/mod.rs), Fire, Aurora (nature.rs), TopoContour (architectural.rs), SolarNebula, InkFlow (hearth.rs) and WindowLight (window.rs).

Bring the noise table: the frame's Lattice (generator/lattice.rs) as a small texture of 32-bit floats read with textureLoad, blended in the shader exactly as Lattice::noise does. Do not port hash(): it needs 64-bit whole numbers. The lattice corners are kept private in lumap-sources, so the processor must hand them out. Coordinates that scroll with the time (Fire, Aurora) are sent relative to the corner of the table, worked out in 64 bits, or they turn coarse after hours. WindowLight needs the dial and the hour in LookPicture.

Read docs/adr/0018-looks-drawn-by-the-graphics-card.md first: it is the design. For each kind: a src/shaders/look_<name>.wgsl with fs_main, a row in SHADERS in crates/lumap-render/src/gpu/looks.rs, and its name in MOVED in crates/lumap-render/tests/look_parity.rs. The processor version is the specification and is not changed. What the processor works out once a frame is sent as numbers, never worked out again in WGSL; angles go through wave().

Done looks like: look_parity green with WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 for every kind moved (within one step of 255 everywhere, or a bound of its own written beside its name with the reason, never above a mean of 2); the flash test unchanged and green; look_costs run and its numbers in the hand-back, labelled with the adapter; each kind looked at once at 1920x1080 (one that counts in pixels gets finer there); one CHANGELOG.md line, only once the app draws them this way. A reviewer who did not write it reads the change: it is rendering.

## Docs & ADRs to update

- `docs/adr/0018-looks-drawn-by-the-graphics-card.md` if the design changes on the way; `CHANGELOG.md`. No guide page: a person presses nothing new.
