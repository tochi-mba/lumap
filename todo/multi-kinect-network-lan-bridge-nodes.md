---
id: multi-kinect-network-lan-bridge-nodes
title: Support authenticated LAN lumap-kinect-bridge satellite nodes for extra Kinect v2 sensors
status: open
priority: 3
area: sources
files: [tools/lumap-kinect-bridge/Program.cs, tools/lumap-kinect-bridge/WireProtocol.cs, crates/lumap-sources/src/live_input/depth_bridge.rs, crates/lumap-sources/src/live_input/kinect.rs, crates/lumap-control/src/lib.rs]
depends: [multi-kinect-simultaneous-enumeration-and-roles]
added: 2026-12-30
---

**What:** Allow `lumap-kinect-bridge` to run on a secondary Windows mini-PC on the local LAN and stream `LMDP`, `LMCF`, and `/lumap/bridge/...` OSC to the main `lumap` host over an authenticated LAN transport (with pairing token, strict LAN-only IP validation, and frame caps).
**Why the user would notice:** Microsoft's Kinect for Windows SDK v2.0 only allows one Kinect v2 per Windows PC. LAN satellite nodes let larger rooms combine two or more Kinect v2 sensors (or place a Kinect v1/v2 across the room without long active USB extension cables).
**How:**
- Keep loopback (`127.0.0.1`) as the unauthenticated default for local bridges.
- Add an opt-in `--remote-host` / `--pair-token` mode using TLS or HMAC-authenticated framing (reusing `lumap`'s existing LAN subnet validation and constant-time token compare) with per-node heartbeat, latency readout, and clock-offset compensation for cross-node skeleton stitching.
- Reject non-LAN targets, oversized frames, and invalid tokens before allocation.
**UI/UX:** Opt-in "Add remote Kinect node" row under the Camera card's advanced fold with a one-time pairing code and connection/latency pill.
**Done when:** Loopback integration tests verify authenticated remote node framing succeeds with valid token, rejects wrong token/oversized payload, tracks node RTT, and cleans up cleanly on disconnect.
**Size:** large. **Value:** 4. **Sure:** 3.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- LAN Kinect satellite nodes and SDK v2.0 one-per-PC limit.
  - `docs/rig/camera.md` -- pairing and security note.
- Security & ADRs:
  - Update `SECURITY.md` with LAN bridge authentication model and add `docs/adr/NNNN-lan-kinect-bridge.md`.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt`.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
