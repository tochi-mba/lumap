---
id: looks-music-breath-is-never-a-flash
title: A look that moves with the music dims by less than a flash, however fast the beat
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/pulse.rs, crates/lumap-sources/src/generator/mod.rs]
depends: []
added: 2026-12-22
---
Found while redrawing Candlelight. A look with no beat answer of its own is dimmed whole by `AudioPulse::pump` (`render_live` in `generator/mod.rs`): up to 30 % between beats and back on each beat. On a bright look that is half of its light, so every beat is a flash as the rule counts them. Three a second is 180 beats a minute; a faster song, or a beat found twice as often as it is, passes it. A copy of three looks (Campfire, Northern lights, the old candle) with the pulse set by hand to its two ends on every other frame counted 15 rises in a second.

The same fault as `looks-pump-is-a-flash-on-wild-music`, added on another branch: keep this one and drop that one.

`GeneratorSource::drawn_pulse` already softens the pulse for the kinds that flash by themselves. Decide with `made-things-stay-safe` (the one limiter at the output) whether that limiter is enough, or whether the pump itself should ease so that it cannot rise more than three times a second.

Done: a test that runs every look at a 240 beats a minute pulse and counts no more than three rises a second in any place.

## Docs & ADRs to update

- `CHANGELOG.md`; the page that describes "Move with the music" if what a person sees changes. ADR: none expected.
