---
id: catalog-procedural-looks-and-audio-sync
title: Add 12 pure-black procedural architectural, kinetic & seasonal Looks plus live AudioPulse beat-sync bus
status: open
priority: 2
area: render
files: [crates/lumap-core/src/project/source_types.rs, crates/lumap-core/src/project/generators.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/autoshow/looks.rs, crates/lumap-core/src/project/tests.rs, crates/lumap-sources/src/lib.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/generator/looks.rs]
depends: []
added: 2026-12-13
---
Expand lumap's visual repertoire with 12 zero-JPEG, GPU/CPU-deterministic, OLED-black procedural Looks (introducing `GeneratorCategory::Seasonal`) and a shared real-time `AudioPulse` bus.

What & Why:
- Many of lumap's 21 Scenes depend on static JPEGs, while `Party` has only 2 looks and seasonal/cozy architectural styles are sparse. Furthermore, 0 of 48 existing generators respond to live audio beats/peaks.

Changes:
1. Add `GeneratorCategory::Seasonal` (`generators.rs`, 9 categories) + 12 net-new `GeneratorKind`s (`ALL: [Self; 60]`) + 12 `LOOKS` (`45 -> 57`) across new modules `crates/lumap-sources/src/generator/{architectural,seasonal}.rs`:
   - Architectural & Kinetic: `TopoContour`, `BauhausGrid`, `SunShafts`, `CrtPhosphor`, `KineticMoire` (capped `< 2 Hz`).
   - Nature & Hearth: `HearthEmbers` (low smoldering coal glow + 36 curling sparks on true black), `SolarNebula`, `InkFlow`.
   - Party & Stage: `LissajousLaser` (parametric 3D harmonic laser ribbons + beat fan rays).
   - Seasonal: `CherryDrift` (sakura petals), `AutumnLanterns` (parallax sky lanterns), `FrostCrystal` (6-fold dendritic frost filigree).
2. Add live `AudioPulse { env, bass, beat_phase, beat_hit }` in `crates/lumap-sources/src/lib.rs` + `SourceSet::set_audio_pulse`, fed from active `Soundtrack` `Heard` beats or live OS `NowPlaying` peak meter when running, and deterministic `AudioPulse::QUIET` otherwise. Add opt-in `audio_reactive` param (`/source/<id>/audio_reactive`).
3. Register standout looks (`LissajousLaser`, `BauhausGrid`, `TopoContour`, `SolarNebula`, `CrtPhosphor`) in `crates/lumap-core/src/autoshow/looks.rs` and sync `README.md`/`site/` count strings cleanly.

Done looks like:
- `GeneratorKind::ALL.len() == 60`, `LOOKS.len() == 57`, `every_generator_is_deterministic_and_consistent`, `no_generator_costs_many_times_what_the_others_do`, `gpu_matches_software_oracle`, pure-black border luminance `< 8/255` checks, and `AudioPulse` beat modulation tests all pass.
