---
id: camera-nudge-vibration-lag-and-rolling-shutter
title: Guard nudge detection against vibration blur, camera lag, and rolling shutter
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/moved.rs, crates/lumap-app/src/editor/moved_tests.rs, crates/lumap-session/src/eyes/trust.rs, crates/lumap-vision/src/second_cam_moved.rs, crates/lumap-vision/src/shift.rs, crates/lumap-vision/src/steady.rs]
depends: []
added: 2026-12-30
---

**What:** Make `NudgeTracker` (`eyes/trust.rs`) and `moved.rs` distinguish transient floor/bass vibration, rolling-shutter skew bursts, and high-latency frame delivery from a sustained physical camera bump, avoiding false lockouts during energetic music while still failing closed on real bumps.
**Why the user would notice:** Heavy bass near a wall mount or a wobbly desk webcam can cause single-frame shear or motion blur that triggers false "camera was moved" warnings and drops hands mid-song. Meanwhile, high camera lag can cause a stale pre-bump frame to briefly re-confirm stillness right after a bump.
**How:**
- Detect horizontal-row shear signatures (rolling shutter) and global sharpness drops (vibration blur) before committing a `MovedFar` or `LostProof` transition in `second_cam_moved.rs` / `eyes/trust.rs`.
- Require two consecutive consistent non-zero shifts (or immediate large shift) with matching direction across top/bottom rows to distinguish permanent bump from oscillating vibration (`steady.rs`).
- Tie `still_since` return-to-trust hysteresis (`RETURN_AFTER` in `eyes/trust.rs`) to frame timestamps plus known camera lag (`seen_delay` in `moved.rs`), so stale buffered frames never prematurely restore trust.
- Keep `check_nudges` running on the background worker thread in `moved.rs` with zero UI frame stalls.
**Done when:** Unit tests simulate bass vibration oscillation, rolling-shutter row shear, stale-lagged frames after a real bump, and sustained 5 px bumps verifying zero false lockouts on oscillation and fast lockout on real bumps.
**Size:** medium. **Value:** 4. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/camera.md` -- document vibration tolerance and lag-aware return-to-trust behavior.
