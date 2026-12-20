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

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.
