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

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Only worth doing if the owner decides to build the Kinect for real** (todo/kinect-decide-wire-or-say-not-yet.md).

**In plain words:** lumap listens for the Kinect helper on a network socket that is set not to wait (`tcp.set_nonblocking(true)` at crates/lumap-sources/src/live_input/depth_bridge.rs line 80). On Windows and macOS the connection it accepts inherits that, so the reader spins without rest (one processor core busy) and, when half a frame has arrived, can start reading the next frame in the middle. Linux does not inherit it, so the tests here pass.

**No UI:** nothing a person sees changes, except that lumap no longer keeps a core busy and depth data no longer turns to rubbish. Platform-specific socket code belongs in `lumap-control::platform` or `lumap-sources::live_input`, where depth_bridge.rs already is.

**Done looks like:** the accepted stream is set to blocking with a read timeout; a partial read is kept and joined with the rest; a test sends one frame in two halves with a 50 ms pause and gets exactly one whole frame; a test on the accepted stream asserts it is blocking, and that test runs on CI's Windows and macOS jobs (say in the pull request that it ran there); the reader's thread sleeps when nothing comes (no busy loop).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
