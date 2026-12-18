---
id: camera-ir-night-vision-detection-and-role
title: Auto-detect IR Night Vision cameras, add Night Vision mode badge, and guard colour/scan jobs
status: open
priority: 1
area: camera
files: [crates/lumap-core/src/project/camera_slot.rs, crates/lumap-sources/src/camera_hub/health.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-app/src/editor/panels/steps/camera_light.rs]
depends: [wifi-camera-ui-rename-and-guided-setup]
added: 2026-12-18
---

Many modern Wi-Fi body cameras (`ZC_M11_*`) and IP cameras have built-in 850nm/940nm infrared (IR) Night Vision LEDs that turn pitch-black bedrooms into clear monochrome frames while projectors are running. In projection mapping, IR Night Vision is a huge superpower -- a camera can see people, hands, bedside movement, and beam intrusions in total darkness without room lights or flashlights -- EXCEPT it switches the picture to monochrome and changes how visible scans/colour tools behave.

Make IR Night Vision first-class in camera health, slots, and role routing:

1. Data model (`crates/lumap-core/src/project/camera_slot.rs`):
   - Add `#[serde(default, skip_serializing_if = "NightVisionMode::is_auto")] pub night_vision: NightVisionMode` (`Auto`, `On`, `Off`) on `CameraSlot` -- ZERO `SCHEMA_VERSION` bump!
   - Expose pure helper `is_monochrome_ir_frame(rgba: &[u8], width: u32, height: u32) -> bool` (sampling pixel saturation `max(r,g,b) - min(r,g,b)` across an interior grid: true when median chroma is near-zero while luminance variance shows real scene detail, avoiding false positives on a pitch-black covered lens!).

2. Health telemetry (`crates/lumap-sources/src/camera_hub/health.rs`):
   - Expose `ir_night_vision: bool` on `CameraHealth` / status snapshot, updated lazily every ~1-2 s when `NightVisionMode::Auto` is active (or forced `true`/`false` by `On`/`Off`).
   - Optionally expose ONVIF/HTTP IR-cut / LED toggle hook trait when a Wi-Fi IP camera supports switching IR LEDs over network (`Off` during visible RGB scan, `On` during overnight ambient/presence).

3. Calm, honest Rig UI & guardrails (`camera_slots.rs`, `camera_light.rs`):
   - Display a crisp `"IR Night Vision"` badge pill on any active IR camera in Rig & Camera Setup (`camera_light::pill` or slot status row), plus a clean selector `Night vision: Auto / IR On / Off (colour)` with hover help explaining what IR mode is great for.
   - **Smart helpful warnings (never cryptic failures):**
     * **Borrow a colour (`BorrowColour`)**: steer gently or show `"This camera is in Night Vision (black & white IR) -- switch off IR LEDs or pick a colour camera for colour sampling."`
     * **Visible Gray-Code Room Scan**: notice if the Main camera's IR LEDs are washing the wall in bright monochrome IR, showing a gentle hint: `"IR Night Vision is on -- great for dark-room tracking, though if the stripes wash out on the wall, switch IR Night mode off during the scan and turn it back on afterwards."`
     * **Dark-room presence / Bedside Path Light / Eye-safe Beam Dimming**: automatically prefer an active `IR Night Vision` camera (or highlight `"Great for pitch-black room sensing"` in `"Looks at"`).

4. Tests & invariants:
   - Pure unit tests for `is_monochrome_ir_frame` (IR grayscale frame vs saturated colour frame vs all-black covered lens vs noisy static), `NightVisionMode` TOML backward compatibility, and UI tests checking the `"IR Night Vision"` badge & colour-job notice. Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only.

Done: lumap recognizes IR Night Vision cameras automatically, shows a clear `"IR Night Vision"` badge with `Auto/On/Off` override, prefers them for dark-room sensing jobs, and gives helpful notices for colour/visible-stripe jobs.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- IR Night Vision badge, `Auto / On / Off` selector, and when IR helps vs hurts (dark-room sensing vs visible scan/colour).
  - `docs/rig/action-camera.md` -- note Wi-Fi body/IP camera IR LEDs and turning IR off briefly if stripes wash out during a visible scan.
  - `docs/ambient/presence.md` -- note pitch-black room presence & 2 AM Path Light benefits with an IR camera.
  - `docs/reference/troubleshooting.md` -- explain washed-out stripes under strong IR LEDs and monochrome Borrow-a-colour notice.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register `"IR Night Vision"` and night-vision mode labels.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-camera-ir-night-vision.md -- document monochrome IR detection heuristic, role routing between visible RGB and IR sensors, and SCHEMA_VERSION stability.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry.
  - Update `tryout/wifi-camera-bodycam-zc-m11.md` (and `tryout/` export) with IR night-mode verification steps.
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
