---
id: split-notify-by-concern
title: Split state/notify.rs before it reaches 1000 lines
status: open
priority: 3
area: companion
files: [crates/lumap-session/src/state/notify.rs]
depends: []
added: 2026-12-22
---
crates/lumap-session/src/state/notify.rs is 992 lines (2026-12-22, read, not run) and holds three things: the road notifications take, Focus / Do Not Disturb, and the companion's manners (talk policy, hush, speaking first, timers done). The next line or two there meets the 1000-line gate. Done: the companion's manners and Focus are each in a file of their own under state/notify/, with no change in behaviour, the tests beside what they test, and no path outside the module changed. No UI: nothing a person sees changes.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
