---
id: overhaul-p7-perform-console-livelock
title: Unify Step 4 & Show Mode into Perform Console + LIVE LOCK with QLab cues & MIDI Learn v2
status: open
priority: 3
area: show
files: [crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/golive.rs, crates/lumap-app/src/editor/state/readiness.rs, crates/lumap-core/src/midimap.rs]
depends: [overhaul-p2-five-workspace-shell, overhaul-p0-showmode-blackout-safety]
added: 2026-12-12
---
Unify fragmented live show controls into a confident QLab/Ableton-grade Perform Console.

What & Why:
- Entering Show Mode throws away the cue table, fade/follow progress bars, pre-show countdown timer, playlist, MIDI/OSC activity feedback, camera status, and projector mini-previews (`show_mode.rs`); clicking surfaces hijacks the Step 4 deck; `F10` skips preflight while preflight misses `blackout == true`, `master == 0`, missing media files on disk, `ffplay` for ambient sound, OSC bind errors, and offline MIDI ports; MIDI Learn (`controllers.rs:483`) lacks target dropdown, min/max ranges, 1-click connect, and deletes by address instead of index (`midimap.rs:125`).

Changes:
1. Replace separate `show_mode_screen` with unified `Perform` Workspace + `LIVE LOCK (F10)` keeping the top safety bus (GO + Double-GO guard, Back, Stop All, Countdown + Cancel/GO Now, Fade bar, Panic Blackout, Master/Music faders + Stereo VU), live Projector Mini-Monitors, Hardware/MIDI/OSC health strip, QLab Cue Table (or Session grid) collapsing Autoshow `Hit`/`Fall` micro-cues under parent Scene rows, and un-hijackable right Console tabs.
2. Harden `Go-Live` preflight for Blackout/Master/missing files/ambient audio/OSC/MIDI/Eco/multi-cam; unify `F10` preflight prompt.
3. Upgrade MIDI Learn with preset OSC address dropdown, min/max scaling, auto port refresh, and per-index `forget_index`.

Done looks like:
- `show_tests` & `golive_tests` verifying `LIVE LOCK` retains cue deck, countdown, mini-monitors, tightened preflight warnings, and per-index MIDI Learn with custom ranges.
