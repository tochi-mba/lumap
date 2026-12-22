---
id: camera-second-one-that-fails-is-left-to-rest
title: A second camera that will not open is not asked again every second
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/moved_handover.rs, crates/lumap-sources/src/camera_hub/mod.rs]
depends: [camera-a-second-camera-takes-over-softly]
added: 2026-12-22
---
Seen by reading, not run. When the main camera is lost in a live show, `choose_hands_camera` starts a second camera that is off. When that one fails to open, or opens and drops, `how_it_is` sees its problem and gives it up; nothing asks the hub for it, so `CameraHub::tick` forgets it, and its pauses (2 s doubling to 8 s in `reopen.rs`) with it. Half a second later it has no problem any more and is chosen afresh: about one attempt a second for as long as the main camera is lost. A network camera with a wrong password is asked with it each time, which may lock the account. One that opens and drops also says the handover line again each time.

Done looks like: a second camera that failed is left alone for a while (doubling, as the hub does) while another one that works is still taken, and the status line says the handover once. A test with a fake second camera that refuses counts the attempts over ten seconds of made-up time.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
