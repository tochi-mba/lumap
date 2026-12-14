---
id: catalog-art-clocks-and-style-packs
title: Add 4 gallery-grade Art Clock faces (Word, SplitFlip, SolarHorizon, Bauhaus) and 3 signature StylePacks
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/project/clockface.rs, crates/lumap-core/src/project/params.rs, crates/lumap-core/src/style_pack.rs, crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs]
depends: []
added: 2026-12-13
---
Expand lumap's wall timepieces with 4 architectural/typographic Art Clocks and 3 new horology/cinema/synthwave StylePacks, with full live parameter control.

What & Why:
- Clocks are the #1 always-on living-room projection piece (and the anchor of `PresenceState::Resting` `clock_only` mode). Lumap's current 4 faces (`Analog`, `Digital`, `Orbit`, `Pulse`) lack iconic typographic & astronomical pieces (`Word` clock, `SplitFlip` Solari display, `SolarHorizon`, `Bauhaus`) and lack specialized Horology / Cinema / Synthwave palettes.

Changes:
1. Extend `ClockFace` (`crates/lumap-core/src/project/clockface.rs`, `ALL: [Self; 8]`):
   - `Word`: 11x10 English typographic matrix (`IT IS TEN PAST NINE`) with 5-minute resolution + 4 corner minute dots + `LightAdaptation::drop_fine_detail` matrix hiding.
   - `SplitFlip`: Oversized Solari mechanical flap `HH : MM` tiles on pure black with center hinge slit and 180ms vertical flip easing (honors `wide` & `hours24`).
   - `SolarHorizon`: Astronomical dial driven offline by `lumap_core::sun::sun_times_unix` (`project.ambient.location`), rendering pure-black horizon, daylight arc, live sun/moon bead, twilight ticks & `HH:MM`.
   - `Bauhaus`: Asymmetric Swiss poster clock with oversized Inter numerals, hairline cross, quarter-circle hour wedge, and sweep second bar (`wide` & `hours24`).
2. Extend `StylePack` (`crates/lumap-core/src/style_pack.rs`, `ALL: [Self; 9]`):
   - `Horology` (obsidian/champagne/burnished brass), `Cinema` (zero-blue low-glare tungsten), `Synthwave` (ultraviolet/ice-white/magenta-amber bloom).
3. Renderer & Live Params:
   - Implement new art faces cleanly in `crates/lumap-sources/src/timepiece/art.rs` (keeping `mod.rs` short), pass `SunLocation` into `ClockSource`, honor `StylePack` + `LightAdaptation`, update `ambient_inspectors.rs` (`24 hours` & `Wide` toggles), and expose `/source/<id>/{face,seconds,hours24,glow}` in `params.rs`.

Done looks like:
- Unit tests verify all 8 `ClockFace`s render deterministically with transparent corners (`alpha == 0`), `Word` lights exact phrase tokens across every 5-min bucket, `SolarHorizon` shifts arc between winter and summer solstice, and all 9 `StylePack`s maintain OKLab contrast across dark and pale walls.
