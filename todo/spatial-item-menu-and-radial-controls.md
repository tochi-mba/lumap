---
id: spatial-item-menu-and-radial-controls
title: Customizable wall contextual menus for Memory Pins and room items using controller, gyro pointer, or hand hover dwell rings
status: open
priority: 1
area: ambient
files: [crates/lumap-core/src/lib.rs, crates/lumap-sources/src/lib.rs, crates/lumap-session/src/helpers.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: []
added: 2026-12-18
---
Once Spatial Memory Pins, Follower screens, and Ambient pieces live on the walls, users want to point at or select any item right in the room and act on it without walking back to the laptop: snooze or dismiss a Memory Pin, move it onto another wall, pin/unpin a Follower, drop a new quick note/timer, toggle an Atmosphere, or switch lights. Every input method deserves UI and interaction feel tuned specifically for how it works in a dark room.

The plan: One adaptive contextual radial/tile menu engine on the wall that tailors layout, confirmation, haptics, sound, skins, and motion to controller, gyroscope pointer, and hand tracking, with full user customization.

**What:**
1. **Context-aware wall actions per selected target (`lumap-core/src/spatial_menu.rs`):**
   - Selecting a **Spatial Memory Pin** shows pin-specific options (`Snooze 15m`, `Move / Grab`, `Wake zone`, `Done / Dismiss`, `Back`).
   - Selecting a **Follower screen** or **Ambient piece** shows (`Pin / Unpin here`, `Grab & Move`, `Next Surface`, `Toggle visibility`, `Save Atmosphere`).
   - Selecting a **Wall Button** or **Empty Wall Spot** lets users trigger quick actions or drop a quick template Memory Pin / toggle **Evening wind-down** / toggle **Focus**.
2. **Three modality-adapted UI/UX modes (auto-switches on active input, or user-locked):**
   - **Controller (`GamepadRadial`):** Compact multi-slice ring around the item with live button glyph hints (`Auto` / `PlayStation` / `Xbox` / `Generic` -- e.g. `Cross`/`A` Confirm, `Circle`/`B` Cancel, `Square`/`X` Grab, `Triangle`/`Y` Quick Pin, `L1`/`R1` step items), stick/D-pad slice selection with deadzone, optional confirm-on-stick-release, lightbar accent colour, and micro haptic ticks on slice change.
   - **Gyroscope Pointer (`GyroFollowMenu`):** Choice of **`FollowPointer`** (the options ring smoothly glides/tethers along with where the gyro pointer is aiming, linked by a subtle beam to the item) or **`AnchoredToItem`** (ring locks around the item while gyro laser-aims across slices). Includes wall-edge clamping / arc flipping so options never clip off a corner, magnetic slice stickiness against wrist tremor, and `L3`/`R3` re-center without accidental clicks.
   - **Hand Tracking (`HandBigButtons`):** Oversized, generously spaced curved tiles designed for webcam precision and zero arm fatigue, with three user-selectable click modes:
     - **`HoverDwell` (default):** Hovering a button draws an animated **circular Dwell Timer Ring** that smoothly fills `0% -> 100%` over configurable `300-2000 ms` (default `700 ms`), pulses softly, and fires the action cleanly without needing a fist or pinch.
     - **`PinchOrFist`:** Hover to focus, pinch or make a fist to click at once.
     - **`DwellOrPinch`:** Dwell ring fills steadily while hovering, or pinch/fist early to confirm immediately.
   - Hand tracking safety guards: `150 ms` frame-drop jitter grace (timer holds/decays smoothly instead of resetting to 0% on one dropped webcam frame), `1.5x` dwell hold + warm warning ring on destructive actions (`Done / Dismiss`, `Remove`), `500 ms` post-click cooldown, and configurable auto-dismiss (`2.5 s`) when the hand leaves view.
3. **Customizable Skins & Animations (`lumap-sources/src/spatial_menu.rs`):**
   - **Six dark-room SDF Canvas skins (`SpatialMenuSkin`):** `MinimalGlass` (default), `NeonArc`, `WarmPaper`, `ArcadeRetro`, `HighContrast`, `CustomAccent` (custom accent tint + backing darkness `0..0.85` + button scale `0.8..1.6`). Every skin respects dark-room projector backing (no `#FFFFFF` flood) and caps luminance under **Evening wind-down**.
   - **Four deterministic animations (`SpatialMenuAnimation`):** `Bloom` (staggered radial spring unfurl), `PopSnap` (crisp scale bounce + click ripple), `OrbitSlide` (smooth orbital glide + rotating highlight arc), and `FadeCalm` (zero-motion crossfade; forced automatically when **Reduced Motion** or Evening wind-down calm mode is active).
4. **Full Control Customizer & Editor Preview (`lumap-app/src/editor/panels/steps/ambient/menu.rs`):**
   - Compact **Wall controls & menus** card in Ambient Room Mode with skin & animation pickers, a live mini-preview swatch showing the chosen skin + animated dwell timer ring, tabbed/segmented **Hand / Gyro / Controller** settings (rebindable Confirm/Cancel/Open/Quick-Pin/Grab/Cycle actions, dwell timing, gyro anchor mode, sensitivity, sound/haptics toggles), and 1-click **Reset defaults**.
   - Persists in `.lumap.toml` & `ambient-room.toml` via `#[serde(default)]` without bumping `SCHEMA_VERSION`; auto-pauses during live Cue shows & wall games; uses undoable session commands and owner locking so dual inputs do not fight.

**Files:** `lumap-core/src/spatial_menu.rs`, `lumap-sources/src/spatial_menu.rs`, `lumap-session/src/state/spatial_menu.rs`, `lumap-session/src/helpers.rs`, `lumap-app/src/editor/panels/steps/ambient/menu.rs`.

**Needs:** Nothing (builds on completed Batch 3 controller pointer, memory pins, grab & snap, and Room Mode).

**Done when:** Deterministic unit tests cover gamepad radial deadzones, gyro `FollowPointer` vs `AnchoredToItem` clamping & anti-jitter stickiness, hand `HoverDwell` timer fill + `150 ms` frame-drop grace + `1.5x` destructive guard + `500 ms` anti-double-click cooldown, all 6 `SpatialMenuSkin` / 4 `SpatialMenuAnimation` frame renders, `#[serde(default)]` round-trips, undoable pin/follower mutations, and egui `kittest` coverage for customizer tabs and reset defaults.
