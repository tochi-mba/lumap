---
id: look-flame-organ
title: New look: Flame organ, a row of flames along the shelf that plays the music
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: A row of real-looking flames along the shelf jumps to the music, one flame for each note
range.

The moment: The bass drops and the left end of the shelf goes up like a blowtorch.

How it works: Sixteen flames stand on the surface's bottom edge, low notes on the left, high on
the right. Each flame's height is its band's loudness, blue at the root and yellow at the tip,
with a little lag and lean so it burns instead of bouncing. Between loud bars they sink to blue
pilot lights. A tall surface gets five big flames. Music from other apps gives only a level, not
bands; then the row shows a travelling wave that grows with the level. With no music, pilot
lights, and one flame now and then licking up as if it is bored.

Settings: flames (5 to 24, default 16, the dial); tint (default fire); flicker (through speed, 0.5
to 2, default 1); Move with the music (on).

Built from: `bands.rs` and `FrameSource::set_audio_bands`, which only the Audio scope uses today;
the `Candle` flame and `blackbody` in `generator/nature.rs`.

Hard part: lag needs memory and looks are drawn from the moment alone. Let the source, not the
drawing, keep smoothed bands and pass them in, so the same bands still draw the same picture. Hold
each flame's fall to a fifth of a second so nothing flickers.

Done when: a test with one band loud lights one flame tall and leaves the rest low; a render of
the pilot lights is never all black.

Cost: light to medium. Only the boxes round the flames are worked out; a quiet shelf is nearly
free.

Size: small. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
