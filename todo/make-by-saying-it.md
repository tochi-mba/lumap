---
id: make-by-saying-it
title: Make your own, step 2: say what you want and the Co-Pilot makes it, shown before it is kept
status: open
priority: 2
area: assistant
files: []
depends: [make-your-own-one-door, make-from-blocks, copilot-first-use-errors-and-memory, copilot-model-and-photo-consent-are-true]
added: 2026-12-22
---
Owner 2026-12-22: 'we should have a way for users to make their own masks and room fx ... from the simple user to the most complex dev should be able to use it and customise as they want'. Part of one ladder (make-your-own-one-door): every made thing - look, room effect, face mask, game, Wall app - is made the same way, at whichever step suits the person, and a thing made at one step can be opened at the next. 'Purple fireflies that follow my hand and burst on the beat' - the Co-Pilot answers with a recipe in blocks (never raw code the person cannot read back; the one exception, as in companion-makes-things-when-asked, is a shader when the owner ticked 'May write shaders'), shown on the wall with Keep / Try again / Change it by hand. Words to a mask: 'a fox with glowing eyes' picks and tints from the mask parts. Needs copilot-first-use-errors-and-memory and copilot-model-and-photo-consent-are-true. UI/UX: one text box on the door, three examples to tap, works by voice where the companion listens; it says what it will cost before the first use and when there is no key it says how to get one or offers steps 1 and 3 instead; a follow-up ('slower, more blue') changes the same thing. What it makes goes through made-things-stay-safe like anything else. Done: a test with a canned answer builds a valid recipe; an answer that is not a valid recipe is refused with words and never drawn.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the one exception to 'never raw code' (a shader, when the owner ticked 'May write shaders') is now said here as in companion-makes-things-when-asked. The two copilot to-dos its text needs were added to depends.
