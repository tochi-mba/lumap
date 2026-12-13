---
id: catalog-living-room-atmosphere-suites
title: Add 5 Living-Room Atmosphere Suites, pure-Rust procedural ambient soundscapes & DS4 Lamp/Haptic choreography
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/haptics/mod.rs, crates/lumap-core/src/haptics/lamp.rs, crates/lumap-sources/src/ambient_sound.rs, crates/lumap-session/src/state/ambient_presets.rs, crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: [overhaul-p5-ambient-studio-presets, catalog-art-clocks-and-style-packs, catalog-pro-room-widgets, catalog-procedural-looks-and-audio-sync]
added: 2026-12-13
---
Combine the new Art Clocks, Pro Widgets, Procedural Looks, offline procedural audio soundscapes, and DS4 lightbar/haptics into 5 one-click Living-Room Atmosphere Suites.

What & Why:
- Currently `AmbientPreset` only offers 3 basic presets (`WarmRoom`, `DeskFocus`, `CalmNight`). Multi-surface coordinated suites with solar time-of-day transitions, subtle click-free procedural room audio, and matching controller glow/haptics deliver an instant flagship living-room experience with zero external media files.

Changes:
1. Extend `AmbientPreset` (`ambient_presets.rs`, 3 -> 8 suites) built atop the non-overlapping auto-zoning & `backdrop = true` engine:
   - `LivingLoft` ("Sunlit loft"): Solar `SunShafts` -> `SolarNebula`, `ClockFace::SolarHorizon`, `DayAgenda`, `StylePack::Gallery`, `AmbientLampMode::DayCycle`, `MorningWind` soundscape.
   - `ListeningLounge` ("Vinyl listening room"): `InkFlow` backdrop, `AudioScope` (`vinyl`), `KineticType` (`.lrc`), `StylePack::Horology`, `LampEffect::AudioPulse`.
   - `Sanctuary` ("Breath & sanctuary"): `SolarNebula` backdrop, `BreathPacer` (`coherent`), `ClockFace::Word`, `StylePack::Organic`, `LampEffect::BreathSync` + gentle breath rumble, `TanpuraDrone`.
   - `CommandStudio` ("Studio telemetry"): `TopoContour` backdrop, `ClockFace::Bauhaus`, `SystemHud`, `StatusTiles`, `StylePack::Synthwave`, desk lamp alert flash.
   - `SeasonalHearth` ("Fireside & seasons"): `HearthEmbers` + season-aware `AutumnLanterns`/`CherryDrift`/`FrostCrystal` overlay, `ClockFace::SplitFlip`, `HabitGrid`, `StylePack::Cinema`, `LampEffect::Candle`, `HearthCrackle`.
2. Pure-Rust 48 kHz Procedural Soundscapes (`crates/lumap-sources/src/audio/soundscape.rs` + `ambient_sound.rs`):
   - `SoundscapeKind`: `RainGlass`, `HearthCrackle`, `MorningWind`, `TanpuraDrone`, `NightCrickets`, generating seamless crossfaded stereo `PcmClip` loops routed through `MixedAudioOut` & `hearing_with_presence` (zero FFmpeg/disk downloads).
3. DS4 Choreography (`haptics/mod.rs`, `haptics/lamp.rs`):
   - Add `LampEffect::AudioPulse` (slew-capped <= 3 Hz) & `LampEffect::BreathSync`, plus gentle living-room `RumblePulse` presets (`BREATH_IN`, `BREATH_OUT`, `MILESTONE`) in `parse_spec`.
4. Surface all 8 Atmosphere Suites in `steps/ambient.rs` and `CommandPalette`.

Done looks like:
- Soundscape unit tests verify click-free seamless loop boundaries (`delta < 0.02`) and bounded stereo output across all 5 `SoundscapeKind`s; `haptics` tests verify `AudioPulse`/`BreathSync` & new `RumblePulse` parsing; `ambient_tests` verify all 8 presets apply atomically in 1 undo step, pass `Project::validate()`, and expose Command Palette entries.
