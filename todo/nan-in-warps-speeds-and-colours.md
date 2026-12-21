---
id: nan-in-warps-speeds-and-colours
title: nan and inf in warp points, video speed and output colour are repaired on open
status: open
priority: 3
area: core
files: [crates/lumap-core/src/project/repair.rs]
depends: []
added: 2026-12-21
---
Left by nan-motion-threshold-does-not-crash: non-finite warp or corner points, video speed = inf and output colour values are not repaired on open. No panic was found by reading, which is weaker than a repair: repair them in repair.rs with a sentence each and a literal-file test.

## Docs & ADRs to update
None expected.
