---
id: mask-make-your-own
title: Face masks: make your own from a photo, a drawing or a template, with parts that move
status: open
priority: 2
area: library
files: []
depends: [face-masks-that-move-with-you, make-your-own-one-door]
added: 2026-12-22
---
Owner 2026-12-22: 'we should have a way for users to make their own masks and room fx ... from the simple user to the most complex dev should be able to use it and customise as they want'. Part of one ladder (make-your-own-one-door): every made thing - look, room effect, face mask, game, Wall app - is made the same way, at whichever step suits the person, and a thing made at one step can be opened at the next. Four ways, plainest first: tap three points on any picture (eyes, mouth) and it becomes a mask; draw on the face outline on the phone (face-paint-it-on-the-phone) and keep it; pick parts from a tray (eyes, brows, nose, mouth, horns, whiskers, cracks, glow) and tint them; for the artist, a template to download - a flat face layout as PNG and a layered file with named layers 'brow-left', 'mouth-open', 'mouth-shut', 'blink' - that lumap reads back so the layers follow the real brows, mouth and blink; for the developer, a mask is a folder: mask.toml (which layer follows what, with what easing, what reacts to the beat) plus PNGs or an optional shader (make-with-a-shader-file) that gets the face points. UI/UX: the mask is on a face on screen (a drawn head that nods and talks, or your own from the camera) the whole time; the eye patches are drawn so the maker sees nothing can go on the eyes; a picture that is too dark to show on skin says so. Done: each way has a test, the template round-trips, a mask from a photo is on a face in under a minute.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D1 decided: light on a face is allowed only for a face lumap was asked to follow, eye patches always, no switch; if the guard camera is lost, following stops at once. somebody-is-in-the-light owns the rule; this to-do already agrees.
