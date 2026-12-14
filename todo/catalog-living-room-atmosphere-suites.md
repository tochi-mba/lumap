---
id: catalog-living-room-atmosphere-suites
title: Living-room atmosphere suites, the rest - put the new art clocks, pro widgets and style packs into the five suites
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient_recipes.rs, crates/lumap-session/src/state/ambient_atmosphere.rs, crates/lumap-session/src/state/lamp_glow.rs]
depends: [catalog-art-clocks-and-style-packs, catalog-pro-room-widgets]
added: 2026-12-13
---
Done already (pr45-atmos): the five suites exist and work (`AmbientPreset::LivingLoft`,
`ListeningLounge`, `Sanctuary`, `CommandStudio`, `SeasonalHearth`, labels "Sunlit loft",
"Vinyl listening room", "Breath and sanctuary", "Studio telemetry", "Fireside and seasons"),
with day/night backdrops on the sun's hours, the season as a layer over the hearth, the
`MorningWind` and `Tanpura` soundscapes (beside Hearth, Rain, Night, Focus), the lamp's
`LampEffect::AudioPulse` (smoothed to 3 Hz) and `LampEffect::BreathSync` (5.5 s in, 5.5 s
out, `/lightbar/breath_rumble` nudges the controller at each turn), the `BREATH_IN`,
`BREATH_OUT` and `MILESTONE` rumbles, cards, LIVE LOCK buttons and palette entries for all nine
atmospheres. The recipes are in `ambient_recipes.rs`.

What is left waits for the two catalog tasks this depends on; the suites use stand-ins today:

- Sunlit loft: `ClockFace::SolarHorizon` in place of the Orbit clock, `DayAgenda` in place of
  the Moon & sun panel.
- Vinyl listening room: `AudioScope` (`vinyl`) in place of the now-playing bar, `KineticType`
  (`.lrc`) beside it, `StylePack::Horology` in place of Gallery.
- Breath and sanctuary: `ClockFace::Word` in place of the hands, `BreathPacer` (`coherent`) in
  place of the quote panel, its `(phase, stage)` driving the same 11 s breath as
  `lumap_core::haptics::breath_at` so wall, lamp and rumble breathe together.
- Studio telemetry: `ClockFace::Bauhaus`, `SystemHud` and `StatusTiles` in place of the Pulse
  clock, the timer and the device line; `StylePack::Synthwave` in place of Neon; a desk-lamp
  flash on a status tile's alert.
- Fireside and seasons: `ClockFace::SplitFlip` in place of the digits, `HabitGrid` added,
  `StylePack::Cinema` in place of Organic.

Also open: the loft's day and night hours are fixed when it is put up (today's sunrise and
sunset); they could follow the sun each day. The soundscapes are made at 24 kHz (the existing
engine's rate), not 48 kHz; room tone carries nothing above 12 kHz, so this only matters if a
new recipe needs it.

Done looks like: the recipes name the new faces, widgets and packs, `ambient_atmosphere_tests`
still pass (every look and widget exists, zones never overlap, one undo step, validate clean).
