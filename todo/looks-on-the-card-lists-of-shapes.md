---
id: looks-on-the-card-lists-of-shapes
title: Graphics-card looks: the twelve with a short list of shapes a frame
status: open
priority: 2
area: render
files: [crates/lumap-render/src/gpu/looks.rs, crates/lumap-render/tests/look_parity.rs]
depends: [looks-drawn-by-the-graphics-card, looks-on-the-card-one-rule-a-pixel]
added: 2026-12-22
---
Move Windows, Blocks, Wireframe, Disco, Hearts (generator/looks.rs), LilacChaser (illusions.rs), Water, Candle (nature.rs), BauhausGrid (architectural.rs), FrostCrystal (seasonal.rs), Caustics (scenes.rs) and SomebodysInThere (door.rs).

Each is a rule for a pixel over a few numbers the processor already works out once a frame: which window is lit, where a drop is, the twelve edges of the cube. Send that list in the uniform buffer. Where the hash is asked at each pixel by the cell it falls in (Disco, Blocks, BauhausGrid), send one value a cell. BauhausGrid and FrostCrystal answer the music in their own way. SomebodysInThere has a dial and WindowLight will need the hour: LookPicture has neither yet, so SomebodysInThere brings the dial (generator/helpers.rs render_tuned is private to the generator today).

Read docs/adr/0018-looks-drawn-by-the-graphics-card.md first: it is the design. For each kind: a src/shaders/look_<name>.wgsl with fs_main, a row in SHADERS in crates/lumap-render/src/gpu/looks.rs, and its name in MOVED in crates/lumap-render/tests/look_parity.rs. The processor version is the specification and is not changed. What the processor works out once a frame is sent as numbers, never worked out again in WGSL; angles go through wave().

Done looks like: look_parity green with WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 for every kind moved (within one step of 255 everywhere, or a bound of its own written beside its name with the reason, never above a mean of 2); the flash test unchanged and green; look_costs run and its numbers in the hand-back, labelled with the adapter; each kind looked at once at 1920x1080 (one that counts in pixels gets finer there); one CHANGELOG.md line, only once the app draws them this way. A reviewer who did not write it reads the change: it is rendering.

## Docs & ADRs to update

- `docs/adr/0018-looks-drawn-by-the-graphics-card.md` if the design changes on the way; `CHANGELOG.md`. No guide page: a person presses nothing new.
