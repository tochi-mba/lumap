---
id: kinect-bridge-socket-blocks-on-windows
title: Kinect bridge: the accepted socket is put back to blocking
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/depth_bridge.rs]
depends: [kinect-decide-wire-or-say-not-yet]
added: 2026-12-22
---
Audit 2026-12-22. On Windows and macOS the accepted TCP socket inherits non-blocking from the listener (depth_bridge.rs 80, 157, 162), so the reader spins a core and can lose frame alignment; Linux tests cannot see it. Done: set_nonblocking(false) with a read timeout on the accepted stream, a partial read never drops alignment, and a test feeds a frame in two halves with a pause.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
