---
id: editor-whole-room-outlines-big-surfaces
title: The whole room draws no outline round a surface that fills most of the picture
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/room_canvas.rs]
depends: []
added: 2026-12-22
---
Found by reading on 2026-12-22 (second reading of editor-room-views-mark-missing-content), nothing was run. room_canvas::outline cuts each side of a quad into 12 pieces (ALONG), and show leaves out a piece longer than 0.05 of the picture, because it takes it for a jump across a step in the room. A side longer than 0.6 of the camera's picture has pieces longer than that, so on a flat wall it is not drawn, and a surface with four such sides has no outline and no name in Whole room. Done looks like: a surface that fills the camera's picture is outlined and named there, a piece that really crosses a step is still left out, and a test says both. UI/UX: no new words or controls; the outline that is there for small surfaces is there for big ones. Docs: none expected.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
