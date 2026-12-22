---
id: content-is-not-drawn-for-nobody
title: Pictures for a projector whose window is closed are not drawn
status: open
priority: 3
area: render
files: [crates/lumap-session/src/state/editor_ops.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 (about line 103): content is still drawn for a projector nobody can see. Measure first what it costs.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
