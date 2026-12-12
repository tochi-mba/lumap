---
id: overhaul-p4-calibration-studio-isolation
title: Build unified Room Calibration Studio with optical Scan Isolation, Pre-Flight, and Quick Scan
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/panels/scan/mod.rs, crates/lumap-app/src/editor/panels/scan/stage.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/scan/session.rs, crates/lumap-app/src/editor/lab/glare.rs, crates/lumap-app/src/editor/live.rs]
depends: [overhaul-p2-five-workspace-shell, overhaul-p0-projector-dpi-focus]
added: 2026-12-12
---
Unify all 13 scattered scan/check modes into one resilient Room Calibration Studio with true optical isolation.

What & Why:
- `scan_running()` (`live.rs:256`) ignores `align`, `beacon`, and `auto_placed`; heavy panels/canvas/`companion_view`/`sync_ambient_room_light`/vision still burn CPU during scans; `power.cap_30fps` throttles scan timing (`frame.rs:405`); `quick_scan_room` bypasses auto-place (`frame.rs:812`); `scan_closeups = true` ambushes Quick Scans with 4 extra minutes (`settings.rs:306`); `"Scan closer"`/`"Look closer"`, `"Check alignment"`/`"Check the outline"`, and `"Drift"`/`"Check position"` are duplicated; `lab/glare.rs:85` projects flat 210 grey instead of the live show; `open_placed_window` fails to keep Snow visible after floating scan.

Changes:
1. Build unified `Room Calibration Studio` modal with two clear tracks: **Quick Scan** (20-30s default, `scan_closeups` moved to opt-in `"Sharpen unsure spots"`, calm progress + collapsible diagnostics, auto-fallback hints & preserved prior scan on failure, guaranteed window open on `"Try Snow now"`) and **Advanced / Verify & Refine Tabs** (deduplicating Closer, Align, Position/Drift, and fixing `glare.rs` `white_field: false`).
2. Add unified `optical_scan_active()` pausing heavy UI panels, source polling, `companion_view`, `sync_ambient_room_light`, and `cap_30fps` while extinguishing controller lightbars and auto-placing displays.
3. Add Step 0 async camera Pre-Flight (stream awake, non-frozen, orientation, exposure lift meter) with plain-English recovery (`Busy by Zoom/OBS`, `Frozen USB`, `Wi-Fi offline -> Retry / Switch Cam / Manual 4-Corner Pin`) + 15s warm-camera grace window across Setup -> Scan.

Done looks like:
- Tests verifying `optical_scan_active()` suspends heavy source/panel work across all optical checks, Quick Scan skips closeups by default, camera error recovery classifies lock/freeze/offline cleanly, and `glare.rs` projects live show frames.
