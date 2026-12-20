---
id: put-back-checked-everywhere
title: A put-back is checked at every control point, and loosened scan thresholds are justified or tightened
status: open
priority: 2
area: tests
files: [crates/lumap-session/src/follow/tests.rs]
depends: []
added: 2026-12-20
---
Test review 2026-12-20 (499 tests read against their code: 398 prove their name). follow/tests.rs 344 asserts corner 0 within 2 px and only that the curved surface is still a Bezier: assert every control point and the carried map on a grid, then run the check again and require Unchanged. Loosened without a stated reason: realign/tests.rs 155 (mean < 1.0 became < 1.8 in 6211064c beside a fix later reverted), depth error < 15 mm became < 50 mm on clean input (2bf9d7d5), within a fifth of a pixel now asserts < 0.3 (93b362ec), Presence: Manual only became any of six states (ambient_tests.rs 478, bedcfaf6). Rescan review and adoption is tested only on hand-built values (scan/rematch_tests.rs 64, 167).

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.
