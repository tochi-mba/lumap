---
id: projector-check-on-open
title: Check the projector has not moved when a scanned show opens or goes live
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/lab/placed.rs, crates/lumap-app/src/editor/state/readiness.rs]
depends: []
added: 2026-12-08
---
On the rig the projector was moved overnight and a door opened: 11 fitted faces were wrong
and nothing said so until the picture was on the wall. Run the projector check
(`lab/placed.rs`: white then black, footprint against the scan's) by itself when a show with a
scan is opened or goes live after a restart, and put its answer on the go-live sheet. In
daylight it may answer "cannot tell"; say so rather than block.

Done: preflight line with a Fix button, tests with fake photos, manual and CHANGELOG.
