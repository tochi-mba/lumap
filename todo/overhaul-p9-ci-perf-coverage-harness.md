---
id: overhaul-p9-ci-perf-coverage-harness
title: Wire all JS/Py/Windows-ffmpeg/updater tests into CI & xtask, raise coverage floors, add perf benchmarks
status: open
priority: 3
area: ci
files: [.github/workflows/ci.yml, xtask/src/main.rs, xtask/src/coverage.rs, crates/lumap-app/src/editor/ui_tests/a11y_tests.rs, crates/lumap-session/src/pace.rs]
depends: [overhaul-p8-decoupled-3plane-engine]
added: 2026-12-12
---
Close CI blind spots, stale coverage baselines, untested modals/SourceKinds, and performance regressions.

What & Why:
- `tests/remote/remote.test.mjs` is orphaned from both CI & `xtask`; `xtask site` omits `tests/lab` & `lumap-assistant`; Windows CI lacks `ffmpeg` (`LUMAP_REQUIRE_FFMPEG=1`) and skips `installer/update-test.ps1`; `xtask/src/coverage.rs` checks stale `MIN_MEASURED_LINES = 27_000` (workspace is 180k LOC) and lower floors than `CLAUDE.md`; `ci.yml`/`release.yml` use unpinned mutable action tags; `lumap-sources` & `lumap-app` lack `proptest`; `a11y_tests.rs` only covers 3 of 20 `SourceKind`s and skips modals; zero Criterion/frame-budget CI benchmarks exist.

Changes:
1. Wire `tests/remote/remote.test.mjs` and `tests/remote/remote-ask.test.mjs` (both stand on `tests/remote/harness.mjs`), `tests/lab`, Windows `ffmpeg`, and `installer/update-test.ps1` cleanly into `ci.yml` + `xtask`; pin workflow actions by SHA. The two remote tests were rewritten with the SSE remote and checked by reading only (no test may be run outside CI), so the first run in CI is their first run: expect to fix what it finds.
2. Update `xtask/src/coverage.rs` `MIN_MEASURED_LINES` and per-crate floors to match current workspace size & `CLAUDE.md`; add `proptest` suites for `lumap-sources` & `lumap-app` parsers.
3. Expand `a11y_tests.rs` across all 20 `SourceKind`s + all modals; add Criterion/headless frame-budget regression tests (`Scene::build_with`, idle UI frame, updater RSS) and expose `/lab/state.perf` p50/p95/p99 metrics from `Pace`.

Done looks like:
- Full `ci.yml` matrix + `xtask coverage` + 20-SourceKind `a11y_tests` + Criterion frame-budget gate pass cleanly.
