---
id: face-follow-a-face-with-light
title: Faces: lumap finds a face and keeps light on it as it moves
status: open
priority: 2
area: vision
files: []
depends: []
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. The groundwork for every face look. A face model gives the outline, eyes, brows, nose, mouth and the head's turn; the room scan turns camera points into projector points at the face's distance (it is in front of the wall, so the wall's map alone is wrong: use the two-camera or size-of-face estimate and let the person nudge 'nearer / further' once). Prediction a tenth of a second ahead from the last few positions; a steadied outline; lost for half a second fades out. The projector's own light on the face must not confuse the tracker (see vision-ir-dark-room-presence-and-hands for an IR camera). Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: a 'Follow my face' tile under Wall apps with one page: stand here, look at the camera, a dot lands on your nose - 'Is the dot on your nose?' Yes / Nudge. Words for each failure: no face, two faces (pick one by raising a hand), too dark, too far. Esc or the Hands-style pill turns it off at once. Done: on drawn faces the light stays within 2 cm at walking-pace head turns in a test, the eye patches are tested to cover the eyes in every frame, a UI test walks the page with a fake face, and a film on a real face is rated.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
