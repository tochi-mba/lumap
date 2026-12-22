---
id: face-plays-the-wall
title: Your face plays the wall: open your mouth and it breathes fire, raise your brows and stars fall
status: open
priority: 2
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. The face as a controller, with the light on the wall behind and around the person, not on them, so the delay does not show and the eyes are never lit. Mouth open: fire, bubbles or a beam of light pours from where the mouth is on the wall; brows up: stars fall; a smile warms the whole room's colour; a head turn pushes the room effect like wind. Works with every room effect as a 'face plays it' switch. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: a card with four rows 'When I [open my mouth / raise my brows / smile / turn my head], [choose]', the same sentence-with-gaps as Make your own game; a try-it view shows a little face that copies yours so you learn what it sees. Done: each sign has a false-fire rate under 2 % on films of talking and eating, a UI test builds one row and sees the wall change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
