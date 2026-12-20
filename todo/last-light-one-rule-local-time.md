---
id: last-light-one-rule-local-time
title: Last Light follows the show's hour, from one rule
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/last_light_src.rs]
depends: []
added: 2026-12-20
---
Wiring review 2026-12-20 (153 claims sampled, 17 not true as written; 356 public items with no production caller). Last Light runs on UTC and never gets presence or the scan (last_light_src.rs 264), and it exists twice: the core evaluator is tests-only, with bed + 8.0 h and bed + 7.5 h inside core. The source calls core and is fed the show's hour. Also the cache-read price is 0.05 for every model (session assistant_loop.rs 266) while the pricing page says 0.1 for Haiku, so the day limit under-counts: check the current prices and fix. The host-only difficulty rule is written twice with different rules.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
