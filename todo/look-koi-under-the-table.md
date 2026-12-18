---
id: look-koi-under-the-table
title: New look: Koi under the table, fish that turn at the table's real edges
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The table top is a dark pond, and slow orange fish turn at its real edges.

The moment: The song starts, and one comes up, breaks the surface with a ring, and rolls over
gold.

How it works: Five to nine koi swim long smooth curves that stay inside the surface. Each body is
eight points that follow the head a moment late, so it bends the way a fish does. Orange and white
patches differ on every one. Fish keep clear of any pin on the surface, so a pin called "bowl"
where the fruit bowl stands makes them swim round it. Rings spread when one rises: on a beat with
music, now and then without. Late at night they slow and gather.

Settings: fish (3 to 12, default 7, the dial); speed (0.3 to 2, default 0.8); tint of the water's
glints (default moonlight blue); Move with the music (on).

Built from: `Surface::pins`, `hash` for the patches, the rings in `nature.rs`, `Canvas::around`.

Hard part: many tables are varnished and throw the light on to the wall. The blurb says matte
tables, or put a cloth on. Keep black patches small: they show the table, not a black fish.

Done when: a test shows no part of any fish crosses the edge or comes within a hand of a pin over
ten minutes; a render is recognised as fish.

Cost: light. About seventy small discs and a few rings.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
