---
id: last-light-presence-and-scan-reach-it
title: Last Light is told who is in the room and given the scan
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/last_light_src.rs]
depends: []
added: 2026-12-21
---
Left from last-light-one-rule-local-time (2026-12-21, which made one rule on local time). Nothing in production calls set_presence_empty_minutes or set_scan, so the early sunset for an empty room and the scan-shaped light never happen. The design panel (content_drop.rs) reads and writes the settings through LastLightParams, a second reader of the table LastLightConfig reads (a test pins that they agree). Also from that review: the cache-read price in assistant_loop.rs about 266, and the host-only difficulty rule written twice.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
