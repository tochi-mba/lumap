---
id: lab-scan-closes-its-sheet
title: A scan started from the lab closes its own sheet when it ends
status: open
priority: 3
area: lab
files: [crates/lumap-app/src/editor/lab/mod.rs]
depends: []
added: 2026-12-08
---
The scan sheet stays Done or Failed until someone closes it, which held a script for 25
minutes before `scan_running` and `scan_outcome` existed. A scan the lab started should close
its sheet when it ends (the outcome stays in the state).

Done: lab test, docs/lab.md.
