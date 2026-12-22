---
id: hands-off-switch-while-live
title: Hands: one switch turns them off in a live show, and off stays off
status: open
priority: 1
area: vision
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. A sign counts after 0.18 s (lumap-core cammap.rs 225 SIGN_HOLD) and can fire Blackout or the recording toggle (see hands-no-false-signs-in-a-full-room, things-that-answer-people). There is no live off-switch: Follow hands is only in Try your hands, which going live closes (try_hand.rs 207), and the remaining stop, Turn the camera off, also ends the film. Camera off is forgotten at restart though the hint says 'It stays off until you turn it on again' (camera_pill.rs 156; the flag is live state only, live_gamepad.rs 333). Slow hand-reading is never told (vision.rs 869 is read only by the lab; HandSight has no slow state). A covered lens is called a dark room. Done: a Hands pill in show mode and on the phone (H key), kept with the show; camera off is kept in settings; a 'hands are slow' state; no sign can black out or record unless the owner ticked it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
