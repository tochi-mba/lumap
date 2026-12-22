---
id: app-make-your-own-in-a-sentence
title: Wall apps: make your own as one sentence with gaps, as games are made
status: open
priority: 2
area: library
files: []
depends: [wall-apps-a-third-kind]
added: 2026-12-22
---
Owner 2026-12-22: 'users need a way to make apps as well like we do for games'. Games are made as one sentence with gaps (docs/interactive/own-game.md, the Game Mode card). The same for a Wall app, with no score and no winner: 'When [a hand / two hands / a controller / the phone / a clap] [touches / draws on / pinches / points at] [this surface / anywhere], [draw a line / place a picture / zoom / move / change the colour / play a sound / write the time]'. Start from Endless canvas, Whiteboard, Photo wall. It runs on the wall while the words are chosen, starts again on a change, is kept with the show, Ctrl+K finds it by name. Sentences that can do nothing are said under it and do not start. Done: three starters, a UI test builds an app by choosing words and sees it draw, a guide page docs/interactive/own-app.md beside own-game.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
