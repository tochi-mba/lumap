---
id: vision-ir-dark-room-presence-and-hands
title: Tune pitch-black room presence, bedside stand-up trigger, beam dimming, and hand tracking for IR cameras
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/motion.rs, crates/lumap-vision/src/hands.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: [camera-ir-night-vision-detection-and-role, night-a-restart-does-not-wake-the-room]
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
   - Make sure Overnight Ambient wake-up, 2 AM Bedside Path Light (`night_standup_path_light`; it fires only when 'Movement wakes the room at night' is on, which night-a-restart-does-not-wake-the-room makes off by default), Beam dimming, and Dark-Room Hands/Air-Gestures consume the IR-tuned motion/hand tracker automatically when an IR camera holds the job.

4. Tests & invariants:
   - Unit tests simulating monochrome IR silhouettes in pitch black, Day->IR switch transient suppression (zero false Presence trigger!), projector global flash rejection, and near-field IR bloomed hand separation. Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only.

Done: Presence, 2 AM bedside stand-up triggers, beam dimming, and dark-room hand tracking run reliably in pitch black on monochrome IR cameras without false triggers from projector flashes or Day/Night IR switching transients.

Where it lives (checked 2026-12-22): crates/lumap-vision/src/motion.rs (`MotionDetector`),
crates/lumap-vision/src/hands.rs, crates/lumap-session/src/state/ambient_presence.rs,
crates/lumap-app/src/editor/live_camera.rs; the camera's card is
crates/lumap-app/src/editor/panels/steps/camera.rs with camera_slots.rs. `IrMode` and any "night
vision" flag were not found by grep in crates/: they come from
`camera-ir-night-vision-detection-and-role`, which this waits for. `night_standup_path_light` is
a rule preset (crates/lumap-core/src/rules/presets.rs) used by
crates/lumap-session/src/state/bedside_dock.rs. Guide: docs/ambient/presence.md,
docs/rig/camera.md, docs/rig/beam-dimming.md, docs/interactive/hands.md.

UI/UX:
- Where: Rig, the Camera card, on the row of a camera lumap knows sees in the dark.
- The tick box, in plain words (the wording above is for tinkerers): **This camera has a filter
  that hides the projector's light**, with the small line under it "Tick this only if you taped
  an infrared-pass filter over the lens." Off by default. It has an accessible name and is saved with the camera,
  not with the show.
- The card says what the camera is good for now, in one line: "Sees in the dark. Good for
  knowing somebody is there and for hands close to it." No "IR", "CLAHE" or "luma" on screen;
  "night vision" is the ordinary word.
- When the camera switches between day and night picture, nothing on the wall may react: no
  path light, no welcome. If lumap cannot tell a switch from a person, it does nothing.
- Failures, each with a next step: the picture is all white ("The camera's own lights are
  shining on something close. Move it back a little."); all black ("The camera's night lights
  seem off. Turn on night vision in the camera's own app."); a projector flash still triggers
  presence ("The projector's light is fooling this camera. Tick the filter box if you have one,
  or lower Sensitivity.").
- The 2 AM path light is light in a dark bedroom: it stays dim, warm, low on the wall, fades in,
  and is never aimed where a face is. This task must not make it fire more often than before on
  the same pictures; the tests say so.
- A live show: presence and hands keep working; nothing of the camera's picture reaches the
  projector.
- CHANGELOG under Changed.

Done looks like, added: the four unit tests above, plus a session test that feeds a day-to-night
switch through the real camera worker (crates/lumap-session/src/vision.rs) and finds no presence
event and no path light, and a UI test that finds the tick box by its name on the Camera card
and that it is absent for an ordinary webcam.

Split when taken:
1. Motion and presence in the dark, with the day and night switch and the projector flash
   ignored (motion.rs, ambient_presence.rs).
2. Hands close to a night-vision camera (hands.rs).
3. The filter tick box and the card's words.
4. Checking each feature that uses presence (wake-up, path light, beam dimming, air gestures)
   on the rig: a card in tryout/.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/presence.md` -- document IR Night Vision dark-room presence reliability, Day/IR switch transient immunity, and bedside stand-up triggers.
  - `docs/rig/beam-dimming.md` -- note dark-room beam dimming with IR cameras.
  - `docs/interactive/hands.md` -- explain dark-room hand tracking and bright near-field IR LED lighting tips.
  - `docs/rig/camera.md` -- document `"IR-pass lens filter (ignores projector light)"` option.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new UI setting labels.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-ir-vision-dark-room-tracking.md -- document monochrome IR normalization, Day/Night switch spike suppression, and IR-pass filter projector immunity.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry.
  - Update dark-room `tryout/` cards (`dark-room-presence-and-kinect-bridge.md` / `wifi-camera-bodycam-zc-m11.md`).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: the feature is 'Beam dimming', never 'Eye-safe' (D1; somebody-is-in-the-light owns the name: it is a comfort, not a safety device). And (audit C21) the 2 AM bedside path light fires only when 'Movement wakes the room at night' is on, which night-a-restart-does-not-wake-the-room makes off by default; added to depends.
