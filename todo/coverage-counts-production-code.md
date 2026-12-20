---
id: coverage-counts-production-code
title: The coverage floors measure production code, and goldens cannot be rewritten by accident
status: open
priority: 2
area: tests
files: [xtask/src/coverage.rs]
depends: []
added: 2026-12-20
---
Test review 2026-12-20 (499 tests read against their code: 398 prove their name). About 28 percent of each crate's src is tests and is counted, so 86 percent measured is roughly 80 percent of production code; core's floor is 75, not the documented 95. UPDATE_GOLDENS=0 rewrites the goldens (golden.rs 77) and a missing golden is taken from CI's own output. Consider cargo mutants in CI on the files that can hurt (rights, money, show mode, scan storage), which finds tests that cannot fail without relying on the author.

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.
