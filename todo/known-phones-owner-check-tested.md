---
id: known-phones-owner-check-tested
title: The owner-only check on Known phones is tested on the real socket
status: open
priority: 1
area: tests
files: [crates/lumap-control/src/web/sync_tests.rs]
depends: []
added: 2026-12-20
---
Test review 2026-12-20 (499 tests read against their code: 398 prove their name). web/phones/http.rs 108 (allow, deny, remove, party-over) is reached at web/mod.rs 532 before the tested router and has no test. web/auth.rs 463 tests role_for, which production never calls (the live resolver is batch7_routes::resolve_caller); soundboard.rs 879 and roles.rs 550 assert on helpers with no caller. Add those routes to sync_tests.rs with a guest cookie over the real socket (403) and delete the dead helpers.

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.
