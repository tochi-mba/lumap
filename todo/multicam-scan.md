---
id: multicam-scan
title: Every second-view and audience camera joins each scan, paced by its own lag
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/scan/session.rs, crates/lumap-app/src/editor/scan/data.rs, crates/lumap-vision/src/graycode.rs]
depends: [multicam-model]
added: 2026-12-08
---
One projection of the patterns, photographed by every view camera. Each camera's lag is measured (black to white step) and the session waits per camera; the finest stripes wait only on cameras that can resolve them (focus.rs widths). Saved to <projector>/views/<camera>/ with the same files; Main's folder unchanged. ScanData gains views. The scan sheet shows a tile per camera. Done: FakeRig with two cameras scans once and writes both. See docs/plans/multi-camera.md.
