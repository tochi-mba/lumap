---
id: autoshow-candle-ink-is-still-a-fire
title: The show maker draws candlelight as a slow fire, not the candle flame
status: open
priority: 3
area: show
files: [crates/lumap-core/src/autoshow/looks.rs, crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-14
---
The library look Candlelight is now one tapered flame in a soft halo (`GeneratorKind::Candle`), but the show maker ink `CANDLE` in crates/lumap-core/src/autoshow/looks.rs is still `GeneratorKind::Fire` at speed 0.45, so the Candlelight scene of a made show fills each surface with a low bed of flame while the look of the same name puts a single candle on it.

Decide which the scene wants (one candle reads well on a small surface, a bed of flame on a long wall) and either switch the ink to `GeneratorKind::Candle` at speed 1.0 or say in a comment why they differ. Update the autoshow tests that name the ink.

Done looks like: the made show and the look agree on what candlelight is, or the difference is deliberate and written down.
