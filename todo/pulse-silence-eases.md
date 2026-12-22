---
id: pulse-silence-eases
title: The music's pulse eases into and out of silence
status: open
priority: 2
area: library
files: [crates/lumap-session/src/pulse.rs]
depends: []
added: 2026-12-22
---
PulseFollower::hear (and, more rarely, follow_with_live) in crates/lumap-session/src/pulse.rs give AudioPulse::QUIET in every frame whose level is under SILENT, and the bar's level again in the next frame that is louder. A song with true silence between its beats therefore takes bass from full to nothing and back within single frames, and a look that follows bass (The sleeping door's eyelids) snaps with it. Found by reading, not run.

Done when: bass falls to nothing over about a second after the sound stops and rises as smoothly, whatever gaps the song has; a test plays a click track with true silence between the clicks and shows no step of bass over a set size between two frames; a look still gets exactly QUIET once it has been silent for that second.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
