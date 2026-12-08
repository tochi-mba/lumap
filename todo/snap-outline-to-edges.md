---
id: snap-outline-to-edges
title: Snap a surface's outline to the edges the camera sees
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/lab/check.rs]
depends: []
added: 2026-12-08
---
Outlines fitted from the scan alone land a few pixels off mouldings. Per side, search a few
camera pixels across it for the strongest edge in the scan's white photo and move the side
onto it; fit planes one face at a time. A lab action and a button in the Map step.

Done: synthetic test where an outline 3 px off comes back, docs, CHANGELOG.
