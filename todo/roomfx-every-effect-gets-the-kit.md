---
id: roomfx-every-effect-gets-the-kit
title: Room effects: bloom, afterglow, easing and big moments for all fifteen, not only Fireflies
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/fx_kit.rs, crates/lumap-vision/src/room_fx/light_kit.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. The biggest lever: room_fx/fx_kit.rs (Afterglow, light_edges_near, easing, BigMoments) and paint/light.rs Bloom are used by Fireflies only; the other 14 have none. All draw at a third of the projector (640x360 for 1080p) at 30 fps, so a 1 px line is 3 projector pixels. No effect has a beginning or an end of its own; a cue crossfade is the only ending. Done: each effect goes through the kit (bloom on its brightest, afterglow on what moves, eased starts and stops, one big moment on a loud passage), each has a 2 s way in and out, and the frame time of each is printed before and after and stays inside the budget.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
