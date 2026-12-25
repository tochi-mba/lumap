---
id: coverage-counts-production-code
title: The coverage floors measure production code, and goldens cannot be rewritten by accident
status: open
priority: 2
area: tests
files: [xtask/src/coverage.rs, crates/lumap-render/tests/golden.rs]
depends: []
added: 2026-12-20
---
Test review 2026-12-20 (499 tests read against their code: 398 prove their name). About 28 percent of each crate's src is tests and is counted, so 86 percent measured is roughly 80 percent of production code; core's floor is 75, not the documented 95. UPDATE_GOLDENS=0 rewrites the goldens (golden.rs 77) and a missing golden is taken from CI's own output. Consider cargo mutants in CI on the files that can hurt (rights, money, show mode, scan storage), which finds tests that cannot fail without relying on the author.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the floors are in `xtask/src/coverage.rs` (workspace 85
%, `("lumap-core", 7_500)` at about line 26, which is 75 %, while CLAUDE.md and
CONTRIBUTING.md say 95 % for core); the goldens test is `software_matches_goldens` in
`crates/lumap-render/tests/golden.rs`, where `UPDATE_GOLDENS` counts as set whatever its
value (`var_os(...).is_some()`), so `UPDATE_GOLDENS=0` rewrites them. No `cargo mutants`
was found in `.github`, `xtask` or CONTRIBUTING.md.

Three separate things. The first two are small and sure; the third is a proposal.

Done looks like:
1. Goldens: only `UPDATE_GOLDENS=1` rewrites; any other value fails with words saying so;
   a missing golden fails the test and names the file, on CI and locally, instead of being
   written. A test for each. The lumap-render skill's text is brought in line.
2. Coverage: the gate leaves test code out of what it counts (files named `tests.rs`,
   `*_tests.rs`, `tests/` folders and `#[cfg(test)]` modules, as far as the report
   allows), prints both numbers once so the change can be seen, and the floors are set
   from the new measured numbers. Then either core's floor is 95 % and met, or CLAUDE.md
   and CONTRIBUTING.md say the true number. The owner decides which: the documents and the
   gate must agree.
3. Mutation testing: a trial run of cargo-mutants on four named files (rights in
   `lumap-control/src/web/roles.rs`, show mode, scan storage, the updater's `flow.rs`),
   with how long it took and how many mutants lived, written into this task. Adding it to
   CI is a new dependency and CI time: a decision for the owner after the trial.

No UI: nothing a person using lumap sees changes. For contributors the "interface" is the
gate's message: when it fails it says which crate, by how much, and the command that
shows the uncovered lines.

Docs: CONTRIBUTING.md (Tests), CLAUDE.md (the coverage floors and the goldens line),
`.claude/skills/lumap-render/`. No changelog line.

Split when taken: 1. goldens cannot be rewritten by accident; 2. coverage counts
production code and the floors agree with the documents; 3. the mutation trial.

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C11: this to-do owns the coverage floors; overhaul-p9-ci-perf-coverage-harness waits for it and no longer sets them from the old base.
