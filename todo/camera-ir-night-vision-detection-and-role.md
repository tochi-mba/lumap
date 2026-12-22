---
id: camera-ir-night-vision-detection-and-role
title: Auto-detect IR Night Vision cameras, add Night Vision mode badge, and guard colour/scan jobs
status: open
priority: 1
area: camera
files: [crates/lumap-core/src/project/camera_slot.rs, crates/lumap-sources/src/camera_hub/health.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-app/src/editor/panels/steps/camera_light.rs]
depends: [night-a-restart-does-not-wake-the-room]
added: 2026-12-18
---
Many modern Wi-Fi body cameras (`ZC_M11_*`) and IP cameras have built-in 850nm/940nm infrared (IR) Night Vision LEDs that turn pitch-black bedrooms into clear monochrome frames while projectors are running. In projection mapping, IR Night Vision is a huge superpower -- a camera can see people, hands, bedside movement, and beam intrusions in total darkness without room lights or flashlights -- EXCEPT it switches the picture to monochrome and changes how visible scans/colour tools behave.

Make IR Night Vision first-class in camera health, slots, and role routing:

1. Data model (`crates/lumap-core/src/project/camera_slot.rs`):
   - Add `#[serde(default, skip_serializing_if = "NightVisionMode::is_auto")] pub night_vision: NightVisionMode` (`Auto`, `On`, `Off`) on `CameraSlot` -- ZERO `SCHEMA_VERSION` bump!
   - Expose pure helper (in `lumap-vision`, not in `lumap-core/project/camera_slot.rs`: looking at pixels is vision, and core stays geometry and the project format) `is_monochrome_ir_frame(rgba: &[u8], width: u32, height: u32) -> bool` (sampling pixel saturation `max(r,g,b) - min(r,g,b)` across an interior grid: true when median chroma is near-zero while luminance variance shows real scene detail, avoiding false positives on a pitch-black covered lens!).

2. Health telemetry (`crates/lumap-sources/src/camera_hub/health.rs`):
   - Expose `ir_night_vision: bool` on `CameraHealth` / status snapshot, updated lazily every ~1-2 s when `NightVisionMode::Auto` is active (or forced `true`/`false` by `On`/`Off`).
   - Optionally expose ONVIF/HTTP IR-cut / LED toggle hook trait when a Wi-Fi IP camera supports switching IR LEDs over network (`Off` during visible RGB scan, `On` during overnight ambient/presence).

3. Calm, honest Rig UI & guardrails (`camera_slots.rs`, `camera_light.rs`):
   - Display a crisp `"IR Night Vision"` badge pill on any active IR camera in Rig & Camera Setup (`camera_light::pill` or slot status row), plus a clean selector `Night vision: Auto / IR On / Off (colour)` with hover help explaining what IR mode is great for.
   - **Smart helpful warnings (never cryptic failures):**
     * **Borrow a colour (`BorrowColour`)**: steer gently or show `"This camera is in Night Vision (black & white IR) -- switch off IR LEDs or pick a colour camera for colour sampling."`
     * **Visible Gray-Code Room Scan**: notice if the Main camera's IR LEDs are washing the wall in bright monochrome IR, showing a gentle hint: `"IR Night Vision is on -- great for dark-room tracking, though if the stripes wash out on the wall, switch IR Night mode off during the scan and turn it back on afterwards."`
     * **Dark-room presence / Bedside Path Light (only when 'Movement wakes the room at night' is on: night-a-restart-does-not-wake-the-room) / Beam dimming**: automatically prefer an active `IR Night Vision` camera (or highlight `"Great for pitch-black room sensing"` in `"Looks at"`).

4. Tests & invariants:
   - Pure unit tests for `is_monochrome_ir_frame` (IR grayscale frame vs saturated colour frame vs all-black covered lens vs noisy static), `NightVisionMode` TOML backward compatibility, and UI tests checking the `"IR Night Vision"` badge & colour-job notice. Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only.

Done: lumap recognizes IR Night Vision cameras automatically, shows a clear `"IR Night Vision"` badge with `Auto/On/Off` override, prefers them for dark-room sensing jobs, and gives helpful notices for colour/visible-stripe jobs.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-core/src/project/camera_slot.rs`
(`CameraSlot`, `LooksAt`); `crates/lumap-sources/src/camera_hub/health.rs` (the struct is
`Health`, with `Reason`; there is no `CameraHealth`); the rows and pill in
`crates/lumap-app/src/editor/panels/steps/camera_slots.rs` and `camera_light.rs`; Borrow a
Colour is `crates/lumap-sources/src/borrow_colour_src.rs` and
`panels/steps/borrow_colour_ui.rs`. Nothing named `NightVisionMode` or
`is_monochrome_ir_frame` exists yet.

Platform note: CLAUDE.md allows `cfg` for platforms in three modules only. The ONVIF or
HTTP IR switch is network code, not platform code, but it is optional above and needs a
real camera: leave it out of the first change and add a task if it is wanted.

Done looks like, added:
- The detector runs in the vision or camera worker, never on the frame loop, at most once
  every 1 to 2 s.
- A black-and-white film on a television in view, a grey wall in daylight and a colour
  camera in a very dim room are not called night vision (three more test pictures).
- UI tests in `ui_tests/camera_tests.rs`: the badge by its words with a fake grey camera;
  the selector's three choices by name; the notice on Borrow a Colour; the scan's hint.
- An old show file without the field opens and saves the same.

UI/UX (the words above are too long and too technical for the card; use these):
- Badge on the camera's row: "Night vision". Hover: "This camera sees in the dark with
  infrared light. Its picture is black and white."
- Selector, labelled *Night vision*: *Find out by itself*, *On*, *Off*. Not "IR-cut" or
  "850 nm" anywhere a beginner reads; those go in the guide.
- Borrow a Colour with only a night-vision camera: "This camera sees in black and white
  just now, so it cannot pick up a colour. Turn its night light off, or choose another
  camera." with *Choose another camera*.
- Scan hint, only when stripes really wash out: "The camera's night light is on and may
  wash out the stripes. If the scan fails, turn night vision off on the camera for the
  scan." Shown once, with *Got it*.
- "Great for pitch-black room sensing" becomes a plain line where the camera's job is
  chosen: "Good for seeing people in the dark".
- The badge is words, not colour alone. No exclamation marks in the app's text.
- Nothing is on the wall. Works the same in a show; the mode cannot change mid-show
  because of a flicker in detection: hold a change for 10 s before it counts.
- Docs as listed below; add "night vision" to `docs/terms.json`.

Split when taken: 1. the detector and the health flag, with the badge; 2. the selector
saved with the camera; 3. the three notices (colour, scan, dark-room jobs); 4. preferring a
night-vision camera for dark-room jobs.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry.
  - Update `tryout/wifi-camera-bodycam-zc-m11.md` (and `tryout/` export) with IR night-mode verification steps.
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: the feature is 'Beam dimming', never 'Eye-safe' (D1; somebody-is-in-the-light owns the name: it is a comfort, not a safety device). And (audit C21) the 2 AM bedside path light fires only when 'Movement wakes the room at night' is on, which night-a-restart-does-not-wake-the-room makes off by default; added to depends.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 5 (layering): is_monochrome_ir_frame reads pixels, so it goes in lumap-vision, not lumap-core; the sentence now says so.
