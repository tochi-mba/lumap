---
id: overhaul-p9-ci-perf-coverage-harness
title: Wire all JS/Py/Windows-ffmpeg/updater tests into CI & xtask, raise coverage floors, add perf benchmarks
status: open
priority: 3
area: ci
files: [.github/workflows/ci.yml, xtask/src/main.rs, xtask/src/coverage.rs, crates/lumap-app/src/editor/ui_tests/a11y_tests.rs, crates/lumap-session/src/pace.rs]
depends: [coverage-counts-production-code]
added: 2026-12-12
---
What is left of this task (the CI wiring, SHA pins, workspace coverage floors, accessibility
walk over every content kind and dialog, property tests, `/lab/state.perf` and the scene-build
budget test are in; see `xtask/src/scripts.rs`, `xtask/src/coverage.rs`,
`crates/lumap-app/src/editor/ui_tests/a11y_tests.rs`, `crates/lumap-session/src/pace.rs`,
`crates/lumap-render/tests/frame_budget.rs`):

- Per-crate coverage floors. `CRATE_FLOORS` in `xtask/src/coverage.rs` still holds the old
  numbers (lumap-core 75 %, others 60 to 70 %) while `CLAUDE.md` promises 95 % for lumap-core.
  The Coverage gate now prints each crate's own lines (`  lumap-core: x/y lines, zz.zz%`): the
  numbers are set by coverage-counts-production-code, which first makes the gate measure production
  code (28 % of `src` is tests) and then sets the floors; this to-do waits for it and only updates
  `per_crate_floors_reject_single_crate_regression` to match.
- Two more frame-budget guards, as headless tests with a budget at least 20 times what a slow
  CI runner takes: one idle editor frame (`LumapApp::frame` in a kittest harness on the demo
  project, a few hundred frames) and the updater worker's memory while it checks (RSS). No
  Criterion (a new dependency).
- The Windows jobs' first runs: the test job now has the installer's pinned ffmpeg and
  `LUMAP_REQUIRE_FFMPEG=1` (video, sound and recording tests run on Windows for the first
  time), and `installer/update-test.ps1` runs after the smoke test. Fix what they find. The film tests on
  Windows are films-tested-on-windows: do them there, not twice.

Done looks like: per-crate floors read from a measured report, the two extra budget tests in,
and the Windows test and installer jobs green with ffmpeg required.

Note (2026-12-14, update-stuck): installer/update-test.ps1 hung in about one run in three in the quiet update (third installer run, /CLOSEAPPLICATIONS) with nothing logged. prepare-upgrade.ps1 now stops everything running from the install folder until it stays quiet, and the test gives each installer 2 min with /LOG and prints the Inno logs, lumap's log and every process started since it began. If it still times out, read that output: a stall inside the Restart Manager means the app should pass /NOCLOSEAPPLICATIONS (prepare-upgrade does the closing).

## Added 2026-12-22 (todo review: checked against the code; read, not run)

As the code stands. `CRATE_FLOORS` in `xtask/src/coverage.rs` still reads lumap-core 75 %,
lumap-vision 70 %, lumap-sources 60 %, lumap-control 70 %, lumap-render 70 %, lumap-session
60 %, lumap-app 60 % (written as 7_500 and so on). `crates/lumap-render/tests/frame_budget.rs`,
`crates/lumap-session/src/pace.rs` and `installer/update-test.ps1` exist. So all three items
above are still open.

No UI: nothing a person sees changes. This is CI, coverage floors and two budget tests. (The
Docs list below names `docs/get-started/window.md` and `docs/terms.json`; neither is touched
by this.) The one thing a contributor reads is `CLAUDE.md`, "Build and test": when the
floors change, the numbers there change with them.

The three items are unrelated and each needs something this container cannot give (a
finished Coverage job's numbers; Windows runners). Split when taken:
1. Per-crate floors from a measured report, with
   `per_crate_floors_reject_single_crate_regression` updated.
2. The two budget tests (an idle editor frame in a kittest harness; the updater worker's
   memory), each with a budget at least 20 times what a slow runner takes. They are the
   CI-side guard for the 8 ms frame target, so say in the test's comment what the real
   target is and that this budget is only a tripwire.
3. The Windows jobs' first runs with ffmpeg required and `update-test.ps1`: fix what they
   find, and say in the hand-back which runs were looked at.

Done looks like, as above; for 3, a green run linked in the pull request, not a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-overhaul-p9-ci-perf-coverage-harness.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C11 and U6: the floors are set once, by coverage-counts-production-code (added to depends); the Windows film tests belong to films-tested-on-windows.
