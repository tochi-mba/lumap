---
id: app-kit-for-developers
title: Wall apps: a kit so a web page, Unity, Godot or TouchDesigner can be an app on the wall
status: open
priority: 3
area: library
files: []
depends: [wall-apps-a-third-kind]
added: 2026-12-22
---
Owner 2026-12-22. The developer's way in, as the game kit is for games (docs/developers/game-kit.md, todo/game-kit-in-ten-minutes.md): an app gets the hands, controllers, the phone and the stage's coordinates in, and sends a picture back (Spout, or a web page lumap draws), with the same 'Check my app' list as 'Check my game'. A manifest names it, its tile picture, what it needs (hands, camera, sound) and what it keeps. Done: a hello-app in docs/developers/app-kit.md that a person gets on their wall in ten minutes with the guide alone, an example of each of web page and Godot, and the manifest is checked with words when wrong.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
