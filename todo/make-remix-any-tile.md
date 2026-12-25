---
id: make-remix-any-tile
title: Make your own, step 1: change one you like - colour, speed, how much, what it reacts to - and keep it as yours
status: open
priority: 1
area: library
files: []
depends: [make-your-own-one-door]
added: 2026-12-22
---
Owner 2026-12-22: 'we should have a way for users to make their own masks and room fx ... from the simple user to the most complex dev should be able to use it and customise as they want'. Part of one ladder (make-your-own-one-door): every made thing - look, room effect, face mask, game, Wall app - is made the same way, at whichever step suits the person, and a thing made at one step can be opened at the next. Every look, room effect and mask already has values (colour, speed, text, intensity; see roomfx-first-seven-hear-the-room for giving every room effect the same drive). 'Change this' opens at most six sliders in plain words (Colour, Speed, How much, How big, Reacts to music, Reacts to people), each a parameter address so OSC, MIDI, cues and undo work, a 'Surprise me' button, and 'Keep as mine' which asks only for a name. UI/UX: it changes on the wall as the slider moves; 'Back to how it was' is always there; the kept one sits in 'Mine' with the original's picture tinted; an expert sees the address beside each slider on hover and can type a number. Done: every built-in tile has at least three sliders, a UI test keeps one and finds it after a restart, a kept remix survives the original being improved.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: 'all fifteen' / 'the fifteen built-ins' now reads 'every room effect'; more are being added.
