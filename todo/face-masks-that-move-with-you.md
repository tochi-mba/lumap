---
id: face-masks-that-move-with-you
title: Face masks: a skull, neon lines, a tiger, a robot, that open their mouth when you do
status: open
priority: 2
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. The look from the film. A set of masks drawn on the face mesh: skull, neon wireframe, tiger, robot, cracked porcelain, galaxy, and for the season Santa's beard and a red nose. Each follows the brows, the blink and the mouth; each has an entrance (it draws itself on from the nose outward) and reacts to the beat. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: tiles with a picture of each on a face; a tap changes mask with a half-second morph; the phone remote has the same tiles so the person wearing it can change it; 'Make my own' takes any picture and pins it to the face with three taps (eyes, mouth). A white or pale face takes light best - say so once, and offer 'brighter' for darker skin and beards rather than leaving it dim. Done: eight masks, each filmed on a face and rated 4.7 or better, frame time inside the budget.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
