---
id: a-hand-on-the-controls-wakes-a-dimmed-room
title: A room that dimmed because nobody was seen lights again when somebody touches the controls
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-session/src/state/ambient_night.rs]
depends: [night-a-restart-does-not-wake-the-room]
added: 2026-12-22
---
Found 2026-12-22 by the third reader of night-a-restart-does-not-wake-the-room, by reading, not run. That change makes a room that STARTED dark after a restart wake when a person touches a control. A room dimmed the ordinary way (the camera saw nobody for a while, no restart) still does not light when the computer is touched: a person sitting at the laptop outside the camera's view stays in a dimmed room. Lead's decision: a real pointer or key event in lumap's own window is a person being here, and brings the room back to the level the hour calls for, eased, never a jump; a phone that joined counts the same; OSC, MIDI, rules and anything a program sends do not (D12: a program is not a person). state/ambient_presence.rs is held by the third crew today: take this after their presence work lands, or hand it to them. Done looks like: a test dims the room by absence, sends one pointer move in the editor window and sees the level rise over the usual ease to the hour's level, not to full; the same with a key; an OSC message does not wake it; at night it wakes to the night level. UI/UX: no new control; the presence line on the ambient card says 'Somebody at the controls' while that is why the room is lit.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
