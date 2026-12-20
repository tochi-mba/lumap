---
id: looks-use-timed-and-relief
title: The first growing look uses TimedLayer and the first embossed one uses relief
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/generator/helpers.rs]
depends: []
added: 2026-12-20
---
generator/helpers.rs has TimedLayer (a layer worked out once per size and only compared with the clock) and relief (a shallow height map lit softly from the upper left). No look uses them yet, so they carry a dead-code allow. Done when one look in production uses each and the allow is gone.

## Docs & ADRs to update

- docs/design/library.md and docs/design/looks.md where a person would notice; CHANGELOG.md.
