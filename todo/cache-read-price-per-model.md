---
id: cache-read-price-per-model
title: The cache-read price is per model, not one multiplier
status: open
priority: 2
area: app
files: [crates/lumap-session/src/assistant_loop.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. CACHE_READ_MULTIPLIER = 0.05 (assistant_loop.rs about 266-269) is applied to every model, but the ratio differs by model, so today's spend count is off for cached input. Check the current Claude pricing page (do not trust memory), give each model its own cache-read and cache-write price in the price table, and test the count. Also: the host-only difficulty rule is written twice (state/player_seats.rs about 356 and lumap-control web/batch6_routes.rs about 29): one place. And LastLightParams reads the same settings table as LastLightConfig a second way.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
