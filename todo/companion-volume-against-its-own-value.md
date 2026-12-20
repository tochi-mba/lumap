---
id: companion-volume-against-its-own-value
title: The companion asks before turning the music up
status: open
priority: 1
area: ai
files: [crates/lumap-core/src/companion/rights.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (core). rights.rs 296-311 judges every /volume against the ambient sound level (session command_bus_tonight.rs 247), and +0.15 steps repeat, so the music can go up without a yes. Compare with that address's own current value.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
