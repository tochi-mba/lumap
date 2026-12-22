---
id: looks-on-the-card-one-rule-a-pixel
title: Graphics-card looks: the eighteen that are only arithmetic and the time
status: open
priority: 2
area: render
files: [crates/lumap-render/src/gpu/looks.rs, crates/lumap-render/tests/look_parity.rs]
depends: [looks-drawn-by-the-graphics-card]
added: 2026-12-22
---
Move these to shaders, in as many changes as reads well: Bricks, ColorCycle, Radar, GridPulse, EdgeChase, Outline, Scan, Kaleidoscope (generator/mod.rs and generator/looks.rs); CafeWall, BarberPole, InfiniteTunnel, SteppingFeet, Waterfall (generator/illusions.rs); MoldingGlow, CompassRose, KintsugiMoon (generator/scenes.rs); KineticMoire, CrtPhosphor (generator/architectural.rs).

Known before starting: canvas.rs cover, smoothstep, off_line, sq, border and vignette are needed by most, so add them to look_common.wgsl with the first. LookUniforms has room for four wrapped angles; Bricks and others need more numbers, so widen it once. EdgeChase, Outline, Scan, InfiniteTunnel and BarberPole move by a share of a loop, not an angle: send that share, already wrapped. KineticMoire and CrtPhosphor answer the music in their own way (moving() in generator/mod.rs), not by AudioPulse::pump: the gain in LookPicture::uniforms must not be applied to them.

Read docs/adr/0018-looks-drawn-by-the-graphics-card.md first: it is the design. For each kind: a src/shaders/look_<name>.wgsl with fs_main, a row in SHADERS in crates/lumap-render/src/gpu/looks.rs, and its name in MOVED in crates/lumap-render/tests/look_parity.rs. The processor version is the specification and is not changed. What the processor works out once a frame is sent as numbers, never worked out again in WGSL; angles go through wave().

Done looks like: look_parity green with WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 for every kind moved (within one step of 255 everywhere, or a bound of its own written beside its name with the reason, never above a mean of 2); the flash test unchanged and green; look_costs run and its numbers in the hand-back, labelled with the adapter; each kind looked at once at 1920x1080 (one that counts in pixels gets finer there); one CHANGELOG.md line, only once the app draws them this way. A reviewer who did not write it reads the change: it is rendering.

## Docs & ADRs to update

- `docs/adr/0018-looks-drawn-by-the-graphics-card.md` if the design changes on the way; `CHANGELOG.md`. No guide page: a person presses nothing new.
