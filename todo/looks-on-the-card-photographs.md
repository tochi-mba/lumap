---
id: looks-on-the-card-photographs
title: Graphics-card looks: the seventeen painted from a photograph
status: open
priority: 2
area: render
files: [crates/lumap-render/src/gpu/looks.rs, crates/lumap-render/tests/look_parity.rs]
depends: [looks-drawn-by-the-graphics-card, looks-on-the-card-many-lights]
added: 2026-12-22
---
Move AstrolabeVault, KyotoWindow and CathedralCorridor (generator/scenes.rs) and the fourteen in generator/scenes_odyssey.rs (AbyssalHallway, OrbitalAirlock, EscherStairwell, BiolumJellyfish, MonolithRift, FloatingSaturn, NocturnalAlley, TesseractPrism, GhibliWorkshop, NeonSubway, PaperForest, UkiyoeStorm, StainedGlassWaltz, StopmotionVillage).

Bring the photograph: uploaded once, kept while the look is up, given back when it is not (the graphics memory a show may use is bounded today by gpu_cache.rs). The processor reads the cut photograph at every pixel of the canvas (Still in scenes.rs); the shader must read it the same way, or this group states its own bound. A tall photograph keeps its own shape whatever shows it (native_size), so its size on the card is the photograph's own shape, and no larger than the photograph has pixels. How the shape meets a wide wall is looks-sharp-and-unstretched, not this.

Read docs/adr/0018-looks-drawn-by-the-graphics-card.md first: it is the design. For each kind: a src/shaders/look_<name>.wgsl with fs_main, a row in SHADERS in crates/lumap-render/src/gpu/looks.rs, and its name in MOVED in crates/lumap-render/tests/look_parity.rs. The processor version is the specification and is not changed. What the processor works out once a frame is sent as numbers, never worked out again in WGSL; angles go through wave().

Done looks like: look_parity green with WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 for every kind moved (within one step of 255 everywhere, or a bound of its own written beside its name with the reason, never above a mean of 2); the flash test unchanged and green; look_costs run and its numbers in the hand-back, labelled with the adapter; each kind looked at once at 1920x1080 (one that counts in pixels gets finer there); one CHANGELOG.md line, only once the app draws them this way. A reviewer who did not write it reads the change: it is rendering.

## Docs & ADRs to update

- `docs/adr/0018-looks-drawn-by-the-graphics-card.md` if the design changes on the way; `CHANGELOG.md`. No guide page: a person presses nothing new.
