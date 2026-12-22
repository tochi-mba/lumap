---
id: layers-of-a-piece-keep-moving
title: A layer on an ambient piece moves instead of standing still
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/editor_ops.rs, crates/lumap-core/src/project/ambient_ops.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 (read from the code, not run). `Editor::poll_sources` lists the sources that are shown and lets the rest rest. For the ambient scene it takes `piece.source` (`Project::ambient_sources_at`) and never the sources of `piece.layers`, which `build_ambient_look_project` draws. So a moving look or a film used only as a layer gets its first picture and then stands still.

Prove it first with a test: a piece with a Plasma layer, polled at two times, gives a new picture for the layer. If it fails, add the visible layers' sources in `ambient_sources_at` (`lamp_glow.rs` lists them that way already).

Done when: that test passes, and a hidden layer still rests.

## Docs & ADRs to update

- User documentation pages: `docs/ambient/day-parts.md`, if what a person sees changes.
- UI copy, glossary & validation: `docs/terms.json` only for a new word.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: `CHANGELOG.md`.
