---
id: looks-short-text
title: A look can carry one short text of its own
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/source_def.rs, crates/lumap-core/src/project/params.rs]
depends: []
added: 2026-12-20
---
Left out of looks-know-hour-beat-and-dial: two of the planned looks need a short text (a label, a message). Add an optional text to SourceKind::Generator with a serde default the way dial was added, /source/<id>/text for looks that have one (GeneratorKind says which and what it is called), and a field in the inspector under the look's own label. Done when one look draws its text and the address has tests.

## Docs & ADRs to update

- docs/design/library.md and docs/design/looks.md where a person would notice; CHANGELOG.md.
