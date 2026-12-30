---
id: perf-heavy-sources-system-hud-and-dome-budget
title: Budget and throttle heavy sources, system HUD polling, and dome preview renders
status: open
priority: 1
area: perf
files: [crates/lumap-sources/src/status/mod.rs, crates/lumap-sources/src/now_playing/mod.rs, crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/source_set_sync.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-render/src/lib.rs]
depends: []
added: 2026-12-30
---

**What:** Enforce per-frame CPU and poll budgets for heavy sources (system status HUD, now-playing metadata, CPU-drawn generators, and dome/preview renders) so background OS queries and high-cost procedural frames never spike frame times or stall projector output.
**Why the user would notice:** Runtime logs show periodic UI stalls when multiple heavy sources run together alongside background checks (like the 150-200 ms nudge checks and per-frame disk/status probes). Giving system HUD polls, media metadata lookups, and dome/preview redraws explicit cadences and frame-time budgets keeps playback silky smooth at 60 fps.
**How:**
- Move OS polling inside `sources/status/mod.rs` and `sources/now_playing/mod.rs` onto background refreshers with explicit intervals (never synchronous system queries on the draw thread).
- Cache `kept_photos` existence checks in `editor/live.rs` instead of calling `Path::exists()` every frame for every scan.
- Track per-source render timing in `source_set_sync.rs` and cap dome/preview offscreen resolution and update rate when frame budget is tight.
- Prefer GPU look paths in `generator/mod.rs` / `lumap-render` where available, and surface a subtle perf warning in dev/lab logs when any source exceeds budget.
**Done when:** Unit tests verify background refresh cadence throttling, bounded frame-budget scheduling, and cached `kept_photos` lookup without repeated filesystem stats on unchanged scan sets.
**Size:** medium. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/performance.md` (if present) -- note heavy-source budgets and system HUD polling cadence.
