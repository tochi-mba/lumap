---
id: scan-retake-tests-end-to-end
title: A person walking through a scan is tested end to end, and the retake caps have tests
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/scan/verify_tests.rs]
depends: []
added: 2026-12-20
---
The per-pair check is tested one unit at a time. Let the scan_through harness spoil one chosen pair (a blob or a nudge), assert the retake happens and the decoded error stays at the steady level. Also test the 8-per-scan cap, the under-1 px carry-on and a retake during the closing white and black: all three are in verify.rs without a test.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

`crates/lumap-session/src/scan/verify.rs` and `verify_tests.rs`; the harness `scan_through` is in `crates/lumap-session/src/scan/session_tests.rs` (about line 356). There is a try-out card `tryout/a-person-walks-through-a-scan.md` for the rig side.

## Done looks like

Four tests, each through `scan_through` with the fake camera, each failing if the rule in `verify.rs` is removed: one spoiled pair is retaken and the decoded error stays at the steady level; a ninth spoiled pair is not retaken (the cap of 8 a scan); a spoil under 1 px carries on with no retake; a spoil during the closing white and black is retaken. If a test shows the product is wrong, fix the product, do not loosen the test.

## UI/UX

No UI: tests only, nothing a person sees changes. If a test finds a fault a person would see (a scan that hangs on retakes), add it as its own task.

## Docs & ADRs to update

- docs/plans/one-scan.md if behaviour changes; none for tests only.
