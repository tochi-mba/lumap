---
id: hands-off-says-what-stays-dark
title: Hands off says that the wall stays dark, and a sign on Master does not jump
status: open
priority: 2
area: vision
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/state/hands.rs]
depends: [hands-off-switch-while-live]
added: 2026-12-22
---
Found 2026-12-22 by reading, not run.

1. In a show that uses the camera only for signs, hands off stops the camera. let_go in live_camera.rs then writes 'The camera stopped, so what a hand or a zone was holding is let go.' over 'Hands are off'. When a sign held Blackout that is not true: the wall stays dark (send_camera_patches). Wanted: after a click on the switch the line says hands are off, and when a blackout was kept it adds that the wall is still dark and B lights it.
2. A sign tied to /show/master as a fader goes to its lowest value when hands go off: from 0 to 1 the wall goes dark at that click; turned round (1 to 0) a wall the sign held at 0 lights up. Decide whether Master stays where it is when hands are switched off, as Blackout does. It touches light in a live show: build it, test it and have it read by somebody else.

Done: a test for a camera that stops because hands went off (blackout kept, the line is true), and one for a sign on /show/master in both directions.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
