---
id: missed-pictures-counted
title: Smooth, or 'missed 12 pictures, Aurora is heavy': every missed picture is counted and has a name
status: open
priority: 2
area: perf
files: [crates/lumap-sources/src/pool.rs, crates/lumap-session/src/pace.rs, crates/lumap-session/src/watchdog.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-render/src/gpu.rs, docs/developers/lab.md]
depends: []
added: 2026-12-15
---
The pause that was added to every frame is gone (pace::next_frame_in). This is the number that
proves it, and every later step.

The plan: A ledger of missed pictures.

**What.** For each projector, count the refreshes that got no new picture, and say where the time
went.

**Why the user would notice.** "Smooth", or "Missed 12 pictures in the last minute: Aurora is
heavy", instead of "41 fps (the show 18 ms)".

**How.** In `show_output_windows`, note the time each projector is drawn. `missed = round(gap /
refresh) - 1`. Keep the last minute, the whole show and the longest gap. Also measure: the waiting
inside `pool.rs`, the style pass, a part called "showing the picture" that stays set after
`frame()` returns (this ends the freeze log's blind spot), and free memory when a step is slow.
Card times through wgpu timestamp queries where the adapter has them, read two frames later. One
function `pace::said()` makes the words. Numbers stay on hover and in `/lab/state`.

**Files.** `crates/lumap-session/src/{pace,watchdog}.rs`,
`crates/lumap-app/src/editor/{frame,outputs}.rs`, `panels/show_mode.rs`,
`crates/lumap-sources/src/{pool,source_set}.rs`, `crates/lumap-render/src/gpu.rs`, `docs/developers/lab.md`.

**Needs.** The projector's refresh rate (winit's refresh_rate_millihertz, kept in MonitorInfo); lumap counts with 60 Hz today.

**Risk and fallback.** It is an estimate from our side. Check it once on the rig with
[PresentMon](https://github.com/GameTechDev/PresentMon), which Microsoft points to for this.

**Done when.** A test feeds gaps of 16, 17, 50 and 16 ms and reads 2 missed. Visible: the live
line says "Smooth".

**Size:** small. **Value:** 4. **Sure:** 5.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.
