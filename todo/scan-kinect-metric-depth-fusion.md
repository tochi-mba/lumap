---
id: scan-kinect-metric-depth-fusion
title: Fuse Kinect metric depth maps into projector room scans and room fields
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/metric_depth.rs, crates/lumap-vision/src/room_features/mod.rs, crates/lumap-vision/src/room_features/evidence.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/session.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-session/src/room/fields.rs, crates/lumap-app/src/editor/live_kinect.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/panels/scan/done_facts.rs]
depends: []
added: 2026-12-30
---

**What:** Capture optional Kinect metric depth maps (in millimetres) during projector scans, validate and fuse them with structured-light parallax evidence in `metric_depth.rs` and `room_features`, persist them on `ScanData`, feed them into `room/fields.rs`, and surface honest scan facts in `done_facts.rs`.
**Why the user would notice:** Structured-light scans alone struggle to separate flat painted lines from real shelves or measure absolute relief on low-texture walls; fusing Kinect metric depth gives real-scale relief and stronger depth-step confirmation while staying optional when no Kinect is attached.
**How:**
- Add `metric_depth.rs` to validate, align, and score millimetre depth frames against projector scan pixels and pass evidence into `room_features/mod.rs` and `room_features/evidence.rs`.
- Store fused metric depth metadata on `ScanData` in `scan/data.rs`, capture/attach snapshots from `live_kinect.rs` and `live.rs`, and process them in `scan/session.rs` and `scan/workers.rs`.
- Pass metric relief into `room/fields.rs` and show plain-English depth-fusion facts in `panels/scan/done_facts.rs`.
**Done when:** Unit tests cover metric depth validation, fusion with parallax evidence, graceful omission when no Kinect is present, persistence in `ScanData`, and room-field construction.
**Size:** large. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- optional Kinect depth fusion during scanning.
  - `docs/rig/scan-details.md` -- metric depth facts reported after a scan.
  - `docs/rig/camera.md` -- using Kinect depth to assist room scans.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new scan-fact labels.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Architecture Decision Record (ADR): Consider `docs/adr/NNNN-kinect-metric-depth-fusion.md` referencing `docs/adr/0025-depth-checked-against-the-photo-edges.md`.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for scanning with a connected Kinect v1 or v2.
