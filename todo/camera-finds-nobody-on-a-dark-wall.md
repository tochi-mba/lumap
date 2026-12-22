---
id: camera-finds-nobody-on-a-dark-wall
title: Live camera reaction finds nobody when the wall behind the effect is dark
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/room/shadows.rs, crates/lumap-session/src/room.rs, crates/lumap-session/src/vision_catch.rs]
depends: []
added: 2026-12-22
---
Found reading Wind Tunnel, 2026-12-22 (from the code, not run). A person is found by a shadow: a place darker than the picture the camera is told to expect. That picture leaves out every effect that follows people (expectation in room/shadows.rs), and only Shadow fill and Shadow monsters put a backlight in its place (backlit in room.rs). So with Wind Tunnel, Kintsugi, Tesla arcs or any other effect the camera only adds to alone on a dark wall, black is expected, nothing can be darker, and nobody is found: the light stays on them while the panel says 'People's shadows join in while the camera watches'. A camera that stopped has the same end: from_camera uses the last mask for ever and never asks Seen::stale. Decision D1 is that light stays off people. Choose: find people another way (motion, Beam dimming's side camera, the effect's own steady light), or say in the panel that nobody can be found on a dark wall. Done: with one such effect alone on a black wall a person in a test picture is found and left dark, or the panel says it cannot; a mask older than Seen::stale allows is not trusted, and the panel says so.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
