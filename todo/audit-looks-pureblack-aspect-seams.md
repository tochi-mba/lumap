---
id: audit-looks-pureblack-aspect-seams
title: Audit polish -- Pure-black projection, portrait aspect fidelity, anti-aliasing, photosafety & seamless loops for Looks and Patterns
status: open
priority: 2
area: render
files: [crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/generator/looks.rs, crates/lumap-sources/src/generator/illusions.rs, crates/lumap-sources/src/generator/scenes.rs, crates/lumap-sources/src/generator/scenes_odyssey.rs, crates/lumap-sources/src/pattern.rs, crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-13
---
Upgrade all 48 built-in Generators, 45 Looks, and Test Patterns so every visual projects cleanly onto real walls with pure-black zero-spill darkness, native aspect ratios, crisp anti-aliasing, and zero loop pops.

What & Why:
- `generator/mod.rs:13` forces a square `256x256` output even though **14 of 18 embedded `assets/scenes/*.jpg` are 9:16 / 2:3 / 3:4 portrait** (losing 60-67% resolution and stretching `1.78x-3.16x` on 16:9 surfaces), and `TestPattern::Grid` draws its "aspect circle" at square `1024x1024` so it always stretches into an oval on 16:9 outputs.
- 11 procedural looks (`Outline`, `Scan`, `Wireframe`, `Aurora`, `Stars`, `Hearts`, `Windows`, `Blocks`, `Bricks`, `GridPulse`, `Disco`) + `Water` (50% bright blue!) + 14 `scenes_odyssey.rs` scenes + `Caustics` bake non-zero background light onto the whole quad instead of true projector black.
- Multiple looks jump abruptly at loop boundaries (`NeonSubway`, `Waterfall`, `Scan`, `Blocks`, `AstrolabeVault`, `AbyssalHallway`, `CafeWall` grid collapse, `KintsugiMoon` corona smear), `Strobe` defaults to 4 Hz (violating `< 3 Hz` photosafety), `KineticColumn`/geometric looks lack AA, and blurbs like `StopmotionVillage` (fireflies) / `PaperForest` (cranes) / `StainedGlassWaltz` (constellations) / `NocturnalAlley` (rain) lack their promised animations.

Changes:
1. Enforce true projector black (`0` RGB on dark/unlit pixels): zero background floors in `Outline`, `Scan`, `Wireframe`, `Aurora`, `Stars`, `Hearts`, `Blocks`, `Windows`, `Bricks`, `GridPulse`; rewrite `Water` as dark-water expanding ripple rings; add soft border `smoothstep` edge vignette + dark-floor crush (`< 0.02 -> 0`) on all 14 `scenes_odyssey.rs` scenes.
2. Aspect & Resolution Fidelity: preserve native portrait aspect for portrait scenes (e.g. `256x456` / `384x512`) and surface-aspect rendering via `render_sized`; render `TestPattern::Grid` at projector/surface aspect so the aspect circle is genuinely circular at 16:9.
3. Seamless Loops, Photosafety & Craft:
   - Fix periodic wraps on `NeonSubway`, `Waterfall`, `Scan`, `Blocks` (prevent upward fly-off when `heights[col] >= 10`), `AstrolabeVault`, `AbyssalHallway`, `CafeWall`, `LilacChaser`, and `KintsugiMoon` horizon mask.
   - Cap `Strobe` default to `<= 2.5 Hz` (with explicit >3 Hz warning); add 1px smoothstep AA across `Radar`, `EdgeChase`, `Bricks`, `Windows`, `Blocks`, `Disco`, `BarberPole`, `CafeWall`, `SteppingFeet`, `KineticColumn` (AA circular discs), and `TestPattern::Grid`, plus light ordered dithering on smooth gradients.
   - Implement missing promised scene details (`StopmotionVillage` rising fireflies, `PaperForest` golden origami cranes, `StainedGlassWaltz` stars, `NocturnalAlley` falling rain, `GhibliWorkshop` flicker lantern), dual-hue `Aurora`, blackbody `Fire` vs tapered `Candlelight`, and animated cellular `Caustics`.

Done looks like:
- Unit tests confirm pure-black background/corners across procedural looks and Odyssey scenes, continuous frame delta across `t = 11.99 -> 12.01` & `19.99 -> 20.01`, `< 3.0 Hz` Strobe photosafety at default speed, native portrait aspect on portrait scenes, circular `TestPattern::Grid` circle at 16:9, and passing `gpu_matches_software_oracle`.
