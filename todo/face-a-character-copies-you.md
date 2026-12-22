---
id: face-a-character-copies-you
title: A character on the wall copies your face: talk and it talks
status: open
priority: 3
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. A big face on the wall or on an object (the moon, a painting, a pumpkin - see look-the-singing-pumpkin, room-somebody-lives-in-the-wall, media-wake-the-painting) copies the person's blink, brows, mouth and head turn, a puppet with no strings. For bedtime stories, parties and films of it. Nothing is projected on the person, so there is no delay to hide and no eye risk. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: pick a character tile, pick the surface it lives on, 'Be it': a small preview of your own face beside the character; a Record button films it with sound through the recorder. Done: six characters, mouth open and shut land within two pictures of the person's, a UI test with a fake face.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
