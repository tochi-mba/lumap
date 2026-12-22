---
id: watchdog-names-every-hang
title: The watchdog names every hang, also one between frames and one in a helper's thread
status: open
priority: 2
area: app
files: [crates/lumap-session/src/watchdog.rs, crates/lumap-app/src/editor/frame.rs]
depends: [freeze-after-telling-the-companion]
added: 2026-12-22
---
What is left after the change of 2026-12-22 (see `docs/plans/untested/watchdog-names-every-hang.md`), which names a hang between frames, in the event loop, and the voice, Co-Pilot, sound mixer and controller threads:

- A notice at the next start that says in plain words what lumap was doing when it stood still and for how long. Today only `lumap logs` says it.
- The microphone helper's reading threads in `crates/lumap-session/src/state/companion_mic.rs` enter themselves with `lumap_core::flight::thread`. The companion's crew holds that file.
- For the owner: outside a show lumap only writes a hang down and never offers to restart, since a hung app cannot say what is unsaved. Should a small helper offer it?

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, watchdog-names-every-hang): Written 2026-12-22, not built or run: see docs/plans/untested/watchdog-names-every-hang.md
