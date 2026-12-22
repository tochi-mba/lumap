---
id: scan-buttons-that-do-what-they-say
title: Scan: Re-align, Scan anyway, Stop and the recovery box do what they say
status: open
priority: 2
area: scan
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The drift check says 'the camera moved since the scan. Scan again.' yet its only primary button is Re-align, which compares by camera pixel and so moves surfaces wrongly (panels/scan/done.rs 861, 875). 'Scan anyway' is offered when the camera sees none of the projector's light and silently returns to the same screen (panels/scan/adjust.rs 179, scan/session_tick.rs 471, 481). A scan that failed for a reason that is not the camera still gets Retry camera / Switch camera (panels/scan/mod.rs 203, preflight.rs 98, 167). Stopping a scan of several projectors deletes the ones already done and says only 'Stopped.' (scan/session.rs 580, panels/scan/mod.rs 236). 'Aim it' only ticks while the Camera card is drawn: leaving Rig freezes it with the squares on the wall and the 3-minute timeout cannot fire (steps/camera_aim.rs 101). 'Scan this projector' on one with no display is not refused (confirm) and the all-projectors message omits the Win+P hint displays.rs 143 has. Minor: no Stop while decoding, scan button lit under blackout, four names for one scan, photo delete without a question. Done: each of these has a test through the UI; Stop keeps finished projectors and says so; aiming ticks in the session.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
