# 0020: Camera IR night-vision detection and role guidance

## Status

Accepted (2026-12-26)

## Context

Many Wi-Fi body cameras (such as `ZC_M11_*`) and IP cameras include 850 nm or 940 nm infrared
(IR) LEDs that turn dark rooms into clear monochrome video. In projection mapping, IR night vision
helps lumap follow people, hands, and beam intrusions in pitch-black rooms, but the same monochrome
feed cannot sample real colours for **Borrow a Colour** and can wash out visible gray-code scan
stripes.

Three constraints shaped this design:

- Layering: pixel analysis belongs in `lumap-vision`, never in `lumap-core`, and must run on the
  background vision worker rather than on the UI thread.
- Stability: `CameraSlot` must stay backward compatible with older show files without bumping
  `SCHEMA_VERSION`, and automatic detection must not flicker mid-show.
- Plain language and D1 honesty: UI copy uses **Night vision** (*Find out by itself*, *On*, *Off*)
  and calls obstruction dimming **Beam dimming** (never a safety device).

## Decision

1. **Project format (`crates/lumap-core/src/project/camera_slot.rs`):** Add
   `#[serde(default, skip_serializing_if = "NightVisionMode::is_auto")] pub night_vision: NightVisionMode`
   (`Auto`, `On`, `Off`) to `CameraSlot`. Missing values default to `Auto`, and `Auto` is omitted
   when saved so old show files open and save identically with zero `SCHEMA_VERSION` bump.
2. **Pure detector (`crates/lumap-vision/src/ir_detect.rs`):** `is_monochrome_ir_frame` samples a
   16x12 interior grid (skipping 10% borders), checking median chroma (`<= 5`), 85th-percentile
   chroma (`<= 10`), mean and 95th-percentile luminance, variance/span, and horizontal neighbor
   correlation (`>= 0.25`). This rejects covered pitch-black lenses, random static, B&W televisions
   inside colour rooms, flat daylight grey walls, and noisy dim colour feeds.
   `NightVisionDetector` rate-limits checks to once every 1.5 s and requires a 10 s hold before
   flipping state.
3. **Worker and health telemetry (`crates/lumap-session/src/vision.rs`,
   `crates/lumap-sources/src/camera_hub/health.rs`):** Each fresh frame on the `lumap-vision`
   worker thread updates `health::set_ir_night_vision(camera, active)` according to
   `NightVisionMode` (`Auto` via `NightVisionDetector`, or forced `On`/`Off`).
4. **UI badges and guardrails (`camera_light.rs`, `camera_slots.rs`, `borrow_colour_ui.rs`):**
   Show rows display the **Night vision** badge, a **Night vision** selector, and a plain hint for
   dark-room jobs ("Good for seeing people in the dark"). **Borrow a Colour** warns when the main
   camera is in night vision and offers **Choose another camera** (opening **Rig**). Visible scans
   show a gentle hint if IR LEDs may wash out stripes.

## Consequences

- Existing show files open unchanged without migration and without bumping `SCHEMA_VERSION`.
- UI threads never scan camera pixels for night vision; detection runs at most every 1.5 s on the
  background vision worker with 10 s hysteresis.
- Network IR-cut / LED toggle commands (ONVIF or HTTP) remain deferred until validated on physical
  cameras.
