---
id: face-on-a-shirt-or-a-held-card
title: Light on a white shirt or a held card: the picture stays on it as you move
status: open
priority: 3
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. The same following, on an easier thing than a face: a white T-shirt becomes a screen (a beating heart, a team shirt, an X-ray of ribs), and a white card or a canvas held in the hands shows a picture that stays on it as it tilts - a magic window. The card's four corners are found the way point-to-place finds a controller's light. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: 'Hold up something white' - lumap outlines what it found and asks 'This?'. Done: the picture stays inside the card's edge in a test at hand speed, with words when the thing is not pale enough.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
