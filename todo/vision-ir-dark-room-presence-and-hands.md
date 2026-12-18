---
id: vision-ir-dark-room-presence-and-hands
title: Tune pitch-black room presence, bedside stand-up trigger, beam dimming, and hand tracking for IR cameras
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/motion.rs, crates/lumap-vision/src/hands.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: [camera-ir-night-vision-detection-and-role]
added: 2026-12-18
---

With a standard RGB webcam, pitch-black projection rooms either show pure dark sensor noise (so presence/hand tracking fails at night) or blow out whenever the projector flashes bright content (triggering false "someone walked in" alerts when a scene changes). An IR Night Vision camera (`ZC_M11_*`, IP cam) lit by 850nm/940nm IR LEDs sees people clearly in total darkness -- especially near-field sleepers getting out of bed or hands waving close to the camera -- if the vision pipeline accounts for IR physics.

Tune motion/presence, beam dimming, and hand tracking for IR Night Vision cameras:

1. IR-aware contrast & noise normalization (`crates/lumap-vision/src/motion.rs`, `hands.rs`):
   - Add an `IrMode` config flag passed from `live_camera.rs` whenever the active camera slot has IR Night Vision active:
     * Normalize luma cleanly (since B=G=R in monochrome IR, avoid wasted 3-channel skin-tone heuristics for hand/motion confidence and disable chroma skin gates in `IrMode`).
     * Compensate for IR **inverse-square bloom** (close hands/faces are hot white under IR LEDs while far walls are mid-grey) using local contrast / CLAHE-style tile stretch or adaptive percentile clamping so fingers stay separate even when bright under IR LEDs.
     * Filter out **auto-IR-cut click transitions**: when a camera toggles between Day Color <-> Night IR, the whole frame flashes/shifts brightness for ~0.5 s -- suppress spurious motion/presence triggers across sudden global mean luminance jumps >= 25%!

2. Projected-light rejection & Optional 850nm IR-pass Filter mode (`ambient_presence.rs`, `live_camera.rs`):
   - Compare global frame change vs localized silhouette change so projector scene fades, strobes, or morning wake gradients NEVER trigger a false 2 AM `"person stood up"` Path Light event while keeping real human motion crisp.
   - Add a clean optional **Camera setup checkbox**: `"IR-pass lens filter (ignores projector light)"` for tinkerers who tape a cheap ~3-pound 850nm IR-pass gel over the lens -- marking the camera as immune to projected light even without subtracting projector frames!

3. Pitch-black Bedside & Dark-Room showcase tie-ins:
   - Make sure Overnight Ambient wake-up, 2 AM Bedside Path Light (`night_standup_path_light`), Eye-Safe Beam Dimming, and Dark-Room Hands/Air-Gestures consume the IR-tuned motion/hand tracker automatically when an IR camera holds the job.

4. Tests & invariants:
   - Unit tests simulating monochrome IR silhouettes in pitch black, Day->IR switch transient suppression (zero false Presence trigger!), projector global flash rejection, and near-field IR bloomed hand separation. Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only.

Done: Presence, 2 AM bedside stand-up triggers, beam dimming, and dark-room hand tracking run reliably in pitch black on monochrome IR cameras without false triggers from projector flashes or Day/Night IR switching transients.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/presence.md` -- document IR Night Vision dark-room presence reliability, Day/IR switch transient immunity, and bedside stand-up triggers.
  - `docs/rig/beam-dimming.md` -- note dark-room eye-safe beam dimming with IR cameras.
  - `docs/interactive/hands.md` -- explain dark-room hand tracking and bright near-field IR LED lighting tips.
  - `docs/rig/camera.md` -- document `"IR-pass lens filter (ignores projector light)"` option.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new UI setting labels.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-ir-vision-dark-room-tracking.md -- document monochrome IR normalization, Day/Night switch spike suppression, and IR-pass filter projector immunity.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry.
  - Update dark-room `tryout/` cards (`dark-room-presence-and-kinect-bridge.md` / `wifi-camera-bodycam-zc-m11.md`).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
