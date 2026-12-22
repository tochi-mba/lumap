---
id: status-tiles-say-when-the-shape-chooses-their-rows
title: Status tiles say when a tall surface sets them two by three
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs, crates/lumap-sources/src/widget/productivity.rs, docs/design/widgets.md]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
Found in the second reading of widgets-drawn-for-the-wall (read, not run). On a surface taller than wide the Status tiles are always drawn two by three (status_tiles in crates/lumap-sources/src/widget/productivity.rs), because three side by side leave no room for their words. A person who picks *3 x 2 tiles* under *Widget mode* sees nothing change and is told nothing.

Wanted: while the widget's surface is tall and *3 x 2 tiles* is chosen, one line under *Widget mode* in the inspector says: "This surface is tall, so the tiles stand two by three." The setting is kept, and is used again on a wide surface. The drawing decides by the body of the widget (Ctx::tall), so the inspector must ask the same rule and not guess from the surface.

Done looks like: a UI test through the real panel finds the line on a door and not on a shelf; docs/design/widgets.md says it in the Status tiles row.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
