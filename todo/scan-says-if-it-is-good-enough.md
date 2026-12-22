---
id: scan-says-if-it-is-good-enough
title: Scan: prove the verdict, then the error map, the warning before the scan and the honest time
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/verdict.rs, crates/lumap-session/src/scan/how_long.rs, crates/lumap-app/src/editor/panels/scan/verdict_ui.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/preflight.rs]
depends: []
added: 2026-12-22
---
The verdict (Good, Usable, Scan again, with a sentence and the buttons that follow it), the shared limits (`scan/verdict.rs`) and the numbers in *Scan details* are written. Build and run them first: `docs/plans/untested/scan-says-if-it-is-good-enough.md` has the tests, what to check by hand and what is unsure. Then run `cargo xtask docs`.

## Still to do

1. The error map (`scan.light.error`, never on screen) as a picture in *Scan details* with a legend in words, and the fold remembered open for an expert, closed for a first-timer.
2. Before the scan: a camera with too few pixels on the lit wall is told on the preflight, with the fix, not in a hover: "This camera sees the wall very small. The scan will be coarse. Move it closer or turn the phone sideways." *Scan anyway* / *I moved it, look again*. The framing check already says a little of this while aiming (`Problem::Far` and `Problem::Small` in `lumap-vision/src/framing.rs`); the preflight does not.
3. The time promise (`how_long.rs`) is about half the measured one: "About 2 minutes" from this camera's real lag, and "longer than usual: this camera is slow" when it is. Its tests pin 43 s and 82 s.
4. With several projectors scanned, only the picked one's verdict shows: mark the others in the projector chooser, so a bad one is not missed.
5. A test that runs a whole scan through a fake camera nudged near the end and reads that the camera moved. The harness (`session_tests.rs`, `run_scan_as`) has a camera that stands still. Today the closing check and the sentence are tested apart.
6. Usable says that a side is weak where the camera sees it at a slant ("The left third is weak...").

## Done looks like

UI tests for the preflight's warning, the error map and the chooser; the nudged scan of 5; a session test that the promised time is within a stated share of the measured one. Accessible names on everything new, nothing of it on the projector. Guide: `docs/rig/scan.md`, `docs/rig/scan-details.md`, CHANGELOG.

## Docs & ADRs to update

- `docs/rig/scan.md` (before the scan), `docs/rig/scan-details.md` (the error map), CHANGELOG; new button names in `docs/terms.json` or `docs/ordinary-names.txt`; `cargo xtask docs`. No ADR expected.

Note (2026-12-22, worktree-agent-a34b388e72d1aedc3): Written 2026-12-22, not built or run: see docs/plans/untested/scan-says-if-it-is-good-enough.md
