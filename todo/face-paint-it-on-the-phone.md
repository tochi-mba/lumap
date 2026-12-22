---
id: face-paint-it-on-the-phone
title: Face paint: draw on a face on your phone and it appears on the real one
status: open
priority: 3
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. The phone shows a plain face outline; what a friend draws there with a finger appears live on the real face and stays put as it moves. Colours, a glow brush, stickers (stars, tears, whiskers), undo, clear, and 'keep this as a mask'. Works for kids' parties and with the Guest role. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: one page on the phone, big brushes, no menus; the wearer sees it in a mirror or on the laptop preview; only the owner can let guests paint a face, and the wearer's phone has a 'wipe it off' button that always works. Done: a page test paints three strokes and sees them on a fake face in projector space, guests cannot paint unless allowed.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
