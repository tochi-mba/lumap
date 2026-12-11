---
id: output-colour-gain
title: Per-output colour gain, measured from a white photo
status: open
priority: 2
area: render
files: [crates/lumap-core/src/project/params.rs, crates/lumap-render/src/software.rs]
depends: []
added: 2026-12-08
---
Projector plus phone camera turn cream into mint (R 0.76 : G 1 : B 0.96 measured). Add
`/output/<id>/gain/r|g|b` (live, undoable; the oracle and the shader change together) and a
"measure from a white photo" button that sets it.

Done: params tests, golden or oracle test, GPU matches oracle, manual.
