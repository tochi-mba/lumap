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

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-session/src/follow/tests.rs`,
`crates/lumap-vision/src/realign/tests.rs`, `crates/lumap-session/src/scan/rematch_tests.rs`
exist. The line numbers and commit ids in the task were read on 2026-12-20: find each assert by
its text, not its number.

No UI: nothing a person sees changes. This is a tests-only task: it tightens what the tests
prove about "Put the picture back" and the scan thresholds. If a tightened test fails, that is
a real fault: add it as its own to-do, do not loosen the test again.

Done looks like: (1) the put-back test asserts every control point and the carried map on a
grid, then runs the check again and gets Unchanged; (2) each of the four loosened thresholds is
either back at its old value and green, or keeps the new value with a comment that says what
was measured and why; (3) rescan review and adoption has one test that goes through a fake scan
and not hand-built values. `cargo xtask ci` green.

Size: one change; if (3) grows, split it off.

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.
