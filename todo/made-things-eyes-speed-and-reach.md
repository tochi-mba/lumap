---
id: made-things-eyes-speed-and-reach
title: Made things: eyes covered on any followed face, slow ones stepped down, and nothing of the computer in reach
status: open
priority: 1
area: render
files: []
depends: [slow-looks-are-said-and-eased]
added: 2026-12-22
---
Left from made-things-stay-safe; the limit on flashes and white is done (lumap-core flash_limit.rs) and holds made things as it holds everything. Every made thing (look, room effect, face mask, game, Wall app), from a person, the Co-Pilot or a shader, also keeps: (1) the eye patches on any followed face, with no switch (D1). (2) A frame-time guard: the one step-down of slow-looks-are-said-and-eased, never a second one; it halves the made thing's resolution, then its rate, with one line of words. (3) One that came from someone else (app-share-and-install) cannot read files, the network or the camera picture itself, only what lumap hands it. Done: a test with a slow shader sees the guard step down and say so; a test for the eye patches on a made mask; a test that a shared thing asking for a file, an address or the camera is refused; all named in docs/make/safety.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
