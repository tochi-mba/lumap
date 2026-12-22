---
id: face-halo-wings-and-crown
title: Halo, wings and a crown: light on the wall behind you that follows you round the room
status: open
priority: 3
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. Stand in front of the wall and wings open behind your shoulders, a halo sits over your head, a crown, antlers for Christmas, a speech bubble with what the companion heard. Drawn on the wall behind the person from where the camera sees them, sized by how far they stand; with several people each gets their own. A forgiving first face look because it is on the wall, not the skin. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: a tile row 'Behind me'; it asks once to stand a step from the wall; guests get one each without choosing. Done: a test with two drawn people keeps each halo over the right head, a film is rated.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
