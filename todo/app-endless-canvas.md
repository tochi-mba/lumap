---
id: app-endless-canvas
title: Endless canvas: draw on the wall and zoom in for ever with two hands
status: open
priority: 2
area: library
files: []
depends: [wall-apps-a-third-kind, hands-no-false-signs-in-a-full-room]
added: 2026-12-22
---
Owner's idea 2026-12-22: like the infinite-zoom paintings, 'use their hands to zoom in and out like Tony Stark'. The first Wall app. One hand draws (builds on hand paint); two hands moved apart or together zoom about the point between them; one open hand drags. Strokes are kept as vectors in a tree of tiles so any spot can be zoomed into and drawn in without end, and zooming out leaves it a small detail; line width follows the zoom at which it was drawn. It works with a mouse and with the phone remote as well, for a room with no camera. Saved with the show; later, 'play the dive' films the zoom from the outermost to the deepest stroke, a dive landing on each bar. Needs hands that do not misfire (fists while talking about 9 %, setting a thing down about 7 % at the last measure), so zoom takes two hands seen for 0.3 s and eases; never one frame. Done: a test draws at three depths 2^40 apart with no loss of precision (positions are per tile, never one f32), a UI test zooms with two fake hands, the frame time stays in the budget with 50,000 strokes, and a film of it is rated 4.7 or better.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
