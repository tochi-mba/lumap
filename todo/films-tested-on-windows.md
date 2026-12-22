---
id: films-tested-on-windows
title: Film playback and recording tests run on Windows
status: open
priority: 2
area: tests
files: [crates/lumap-sources/src/video/tests.rs]
depends: []
added: 2026-12-20
---
Test review 2026-12-20 (499 tests read against their code: 398 prove their name). Six cfg(unix) tests never run where shows run: video/tests.rs 141, 210, 338, 487 and record/tests.rs 166, 197. Rebuild them on the real ffmpeg CI has on Windows. The run lines at music_tests.rs 492, 545 name the wrong crate, so they run zero tests and exit green. project/tests.rs 29 atomic passes with a plain fs::write. tests/remote loads 3 of 15 scripts, never reads the CSS that hides controls, and its fake fetch answers 200 to any URL.

Added 2026-12-22 (to-do review).

Checked: `crates/lumap-sources/src/video/tests.rs` has six `#[cfg(unix)]` tests today (lines
120 to 470), and `record/tests.rs` has more. The platform rule says no `cfg(unix)` outside
the three platform places in production code; tests may, but then they do not run where
shows run. `crates/lumap-app/src/editor/ui_tests/music_tests.rs` was looked at for the "run lines" and none was found
by grep for "cargo test -p": look for the doc comments that tell how to run a test.

No UI: nothing a person sees changes. This is about tests proving what they say.

This file holds five separate faults. Split when taken:
1. The `cfg(unix)` film and recording tests rebuilt to run on Windows CI with real ffmpeg
   (what they need from unix is probably a shell script standing in for ffmpeg: use a small
   test binary or the real one).
2. Run lines that name the wrong crate, so a person copying them runs zero tests.
3. `project/tests.rs` `save_and_load_are_atomic_and_create_dirs` proves atomic writing (kill
   or fail the write half way and find the old file whole).
4. `tests/remote`: load every script the page loads, read the CSS that hides controls, and a
   fake fetch that answers 404 to routes the server does not have.

Done looks like: CI's Windows job runs the six film tests (the PR shows the run), each of
the mended tests fails when its feature is broken on purpose (say how that was tried).

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U6: bullet 3 of overhaul-p9-ci-perf-coverage-harness is this work; it now points here.
