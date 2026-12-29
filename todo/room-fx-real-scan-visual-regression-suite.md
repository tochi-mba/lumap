---
id: room-fx-real-scan-visual-regression-suite
title: Add quantitative metrics and before/after sheets to real_scan_room_fx
status: open
priority: 1
area: looks
files: [crates/lumap-session/examples/real_scan_room_fx.rs]
depends: []
added: 2026-12-29
---
Needed to verify every Room FX upgrade objectively on real user scans without relying only on eyeballing single frames.

**Done looks like.**
- `crates/lumap-session/examples/real_scan_room_fx.rs` prints per-scan quantitative metrics (`unreached_bleed_pct`, `peekaboo_count`, `cobweb_lit_px`, `coral_lit_px`) for every rendered effect.
- Renders additional effects (`kintsugi`, `fireflies`, `wind_tunnel`, `topography`) alongside the existing 13.
- Supports an optional `--before <dir>` flag that writes side-by-side `<scan>_before_after_<fx>.png` and `<scan>_before_after_sheet.png` comparisons.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/reference/whats-new/0-17.md` (mention real-scan visual regression metrics if surfaced).
- ADR: none.
