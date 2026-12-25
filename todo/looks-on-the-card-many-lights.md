---
id: looks-on-the-card-many-lights
title: Graphics-card looks: the seven that add up many small lights
status: open
priority: 2
area: render
files: [crates/lumap-render/src/gpu/looks.rs, crates/lumap-render/tests/look_parity.rs]
depends: [looks-drawn-by-the-graphics-card, looks-on-the-card-one-rule-a-pixel, looks-on-the-card-noise]
added: 2026-12-22
---
Move Stars (nature.rs), HearthEmbers (hearth.rs), CherryDrift, AutumnLanterns (seasonal.rs), LissajousLaser, SunShafts (architectural.rs) and KineticColumn (illusions.rs).

Bring the lights: each small light is a quad the size of its reach (Canvas::around, Canvas::light), added up in a 16-bit float texture, then tinted, dithered and rounded once at the end. Rounding each light to a byte would lose the dim ones. The processor works out where every light is, as now, and sends the list. HearthEmbers needs the noise table for its coals. LissajousLaser is two pixels wide by design, so at 1920 it is a much thinner line: decide its width by looking. Stars has a dial and SunShafts knows the hour.

Read docs/adr/0018-looks-drawn-by-the-graphics-card.md first: it is the design. For each kind: a src/shaders/look_<name>.wgsl with fs_main, a row in SHADERS in crates/lumap-render/src/gpu/looks.rs, and its name in MOVED in crates/lumap-render/tests/look_parity.rs. The processor version is the specification and is not changed. What the processor works out once a frame is sent as numbers, never worked out again in WGSL; angles go through wave().

Done looks like: look_parity green with WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 for every kind moved (within one step of 255 everywhere, or a bound of its own written beside its name with the reason, never above a mean of 2); the flash test unchanged and green; look_costs run and its numbers in the hand-back, labelled with the adapter; each kind looked at once at 1920x1080 (one that counts in pixels gets finer there); one CHANGELOG.md line, only once the app draws them this way. A reviewer who did not write it reads the change: it is rendering.

## Docs & ADRs to update

- `docs/adr/0018-looks-drawn-by-the-graphics-card.md` if the design changes on the way; `CHANGELOG.md`. No guide page: a person presses nothing new.
