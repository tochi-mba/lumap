---
id: a-shows-game-port-on-this-computer-asks-too
title: A show that sends hands to a port on this computer asks first
status: open
priority: 2
area: game
files: [crates/lumap-session/src/state/hands.rs]
depends: []
added: 2026-12-22
---
Found by the second reading of game-mode-follows-hands-by-itself: host, port, Game Mode and its box are saved in the show, the box is ticked by default, and sending to this same computer needs no yes. So a show from a stranger can make hands be followed and sent to a local port without anybody agreeing. Wanted: the first time a show not made here wants that, a person at this computer is asked, as for another host. Done: a test opens such a show and nothing is followed or sent until the yes.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
