---
id: places-for-text-lie-on-one-thing
title: The places lumap offers for text and a clock lie inside one real thing
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/text_bands.rs,crates/lumap-app/src/editor/panels/steps/content_features.rs,crates/lumap-session/src/follow.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. The text places are fifteen fixed boxes that never look at the room: none of the 15 fits inside one surface of either hand-made map. Offer the largest upright rectangle inside one found face, level on that wall, with a margin, light and focus measured (safe_map.rs has the measures), and nothing when nothing fits. Best for clock must ask whether the text fits at a readable height. Follow's faces have an invented sharpness of 0.85 shown as a percentage: measure it or do not show it.

## Docs & ADRs to update
docs/rig/scan.md
