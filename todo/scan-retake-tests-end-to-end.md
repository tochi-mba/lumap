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

## Docs & ADRs to update

- docs/plans/one-scan.md if behaviour changes; none for tests only.
