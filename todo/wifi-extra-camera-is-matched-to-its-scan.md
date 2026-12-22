---
id: wifi-extra-camera-is-matched-to-its-scan
title: An extra Wi-Fi camera is matched to what it scanned
status: open
priority: 2
area: scan
files: []
depends: []
added: 2026-12-22
---
Found by reading (2026-12-22, not run): an extra camera whose key is a wificam:// address is never matched to its scan. crates/lumap-session/src/scan/multicam.rs finish saves the camera's device_name(), while crates/lumap-session/src/scan/eyes.rs is_camera compares that with hub_key(). So such a camera's part of a scan is never found: the Who sees what map says 'nothing from' it and nothing can be placed on the wall through it. Verify first with a test that scans with a fake extra camera whose hub key differs from its device name. Done: one rule for a camera's identity used by both the save and the look-up, the test passes, and an old scan saved under the device name is still found. UI/UX: none of its own; the camera's row and the map then tell the truth.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
