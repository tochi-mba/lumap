---
id: camera-live-show-silent-relock-and-intercue-dots
title: Add silent live-show re-lock and inter-cue micro-dot verification
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/moved.rs, crates/lumap-vision/src/realign.rs, crates/lumap-vision/src/realign/dots.rs, crates/lumap-vision/src/realign/room_vote.rs, crates/lumap-session/src/scan/guard_spots.rs, crates/lumap-session/src/eyes/handover.rs]
depends: []
added: 2026-12-30
---

**What:** During a live show, silently confirm or re-lock a mildly bumped camera using ambient room geometry (no flashes during bright cues) and optional sub-perceptual inter-cue micro-dot checks when transitioning through dark beats or blackout cues, without offering full rescans or jarring overlays mid-performance.
**Why the user would notice:** Today `watch_camera` pauses full `EVERY` (15 s) checks whenever `self.editor.show_mode` is true, and `HandoverPillInfo` never offers a full rescan during live shows. If a camera gets nudged lightly during a show with no backup camera, hands stay dropped for the whole evening even when a quiet dark transition could safely verify and re-lock it.
**How:**
- Allow low-impact background ECC room-edge checks during `show_mode` when a camera is marked `untrusted`, using `room_vote.rs` to verify static wall alignment before quietly restoring trust.
- When a cue fades through dark/blackout (or operator taps a quiet Re-check action), optionally flash brief balanced `realign/dots.rs` micro-dots using saved `guard_spots.rs` spots to measure exact post-bump shift.
- Respect `HandoverPillInfo`: never pop a modal rescan prompt in `show_mode`, and log every silent re-lock event cleanly with before/after residual error.
- Keep CPU work strictly on the background worker thread so live show FPS never drops.
**Done when:** Unit tests verify silent room-edge re-lock during `show_mode` when the camera is returned to place, inter-cue dot verification during a dark transition, and zero UI interruptions or full-rescan offers while live.
**Size:** medium. **Value:** 4. **Sure:** 3.

## Docs & ADRs to update

- `docs/rig/camera.md` -- explain quiet re-lock behavior during live shows.
- `docs/show/live.md` (if present) -- note inter-cue verification during dark transitions.
