# lumap Manual Try-Out & Rig Test Strategy

This directory holds lumap's dedicated manual try-out cards (`tryout/*.md`) and the
day-to-day test plan managed by `scripts/tryout.py`.

## Core Rule: Never Hide Untested Features

**Features are NEVER hidden, disabled, or gated by `status: untested`.**

Every feature built on lumap ships live. Try-out cards exist purely so the owner
can see everything that changed, what gear and time each check needs, how to
test it cleanly (including edge cases), and where to log pass, fail, or
follow-up fixes.

## The 4-Layer Test Strategy

### Layer 1: Automated Verification (`cargo xtask ci`)

Runs continuously on every change with zero hardware required:

- Rust unit, integration, and `proptest` suites across the workspace
- `egui_kittest` UI and accessibility suites (`every_control_tests`, `a11y_tests`)
- Phone Remote fake-DOM page tests (`node --test tests/remote/*.test.mjs`)
- Python suites (`tests/lab`, `python/lumap-assistant/tests`, `tests/tryout`)
- Repo hygiene and docs gates: `check-docs`, `check-site-docs`, `file-lengths`, and
  `check-platforms-isolation`

### Layer 2: Headless Visual Proof (`LUMAP_PICTURES`)

Deterministic offscreen captures written to `%USERPROFILE%\Downloads\lumap visuals\`
(and exported checklists such as `tryouts.html`) so layout, contrast, gallery
thumbnails, and dark-room readability can be visually inspected before plugging
in physical hardware.

### Layer 3: 5-Minute Laptop-Only Smoke (`laptop-5min`)

A fast pre-rig confidence pass requiring only the laptop (`gear: [laptop-only]`):

- Studio top bar, live toggles, hover/focus press previews, and Library tiles
- Screens capture picker, privacy blackout (`Cover all`), and Simulated Wall
- AI Companion instant turn reaction, One-Box offline commands, voice, and hush
- Contextual `F1` / `?` help opening offline docs

### Layer 4: Hardware-Grouped Rig Try-Out Sessions

Grouped by physical setup so you only wire up each piece of gear once:

1. **`dark-room-projector`**: Projector + room surfaces, Hidden Strip Lights,
   Last Light, crisp projector-resolution cutout masks, generative scenes, and
   pitch-black presence / beam dimming with plug-and-play Kinect v1/v2 depth
   sensors.
2. **`phone-remote-sofa`**: Known phones, Guest isolation, resilience against
   stalled requests, Trackpad, Couch Keyboard, Cast/Flick, Gyro Pointer, On the
   Wall inventory, Wall Sketchpad, Camera Palette Sampler, Walk the Room,
   Phone Pocket, Private Second Screen, and NFC shortcuts.
3. **`audio-rig`**: Speaker knock calibration (`Find my speakers`), surround
   propagation, surface-anchored clock chimes, Spatial Soundboard mini-map,
   and Gyro pointer spatial audio.
4. **`camera-and-scan`**: Phone as a camera, Borrow a Colour, Wi-Fi cameras and
   their password, Scan the room and Fit all to scan, Snap to edges, Room FX
   occluder anchoring and upright scan planes, Try your hands, dark-room
   presence, Vision OSC multi-hand/touch, and plug-and-play Kinect v1 (Xbox 360,
   12V power, SDK v1.8, tilt motor) and Kinect v2 (Xbox One, USB 3.0, SDK v2.0)
   depth sensors.
5. **`party-multiplayer`**: Up to 8 phones as players, Crowd voting & Cheer
   pulses, Adaptive Room Game Kit (`stage.json` v2 + spatial audio OSC), and
   controller gyro radial menus & grab/snap.
6. **`overnight-ambient`**: Room Mode consolidation, Follower screens & zones,
   Saved room Atmospheres, 24-hour Day strip & automation catch-up, Bedside
   Nightstand Dock (`/dock` + Path Light), Evening Wind-down, Focus/Quiet Hours,
   Wall Action Buttons, Memory Pins, and Home Assistant / webhooks bridge.

## Day-to-Day Commands

```powershell
# See the full session-by-session plan
python scripts/tryout.py plan

# Filter plan or next card to the gear on hand
python scripts/tryout.py plan --gear laptop-only
python scripts/tryout.py next --session laptop-5min

# Log a pass with notes
python scripts/tryout.py pass studio-top-bar-and-press-preview --note "All toggles crisp on Simulated Wall"

# Log a failure and auto-create a matching todo/fix-<id>.md task
python scripts/tryout.py fail hidden-strip-lights-and-shadow-gap --note "Gap slider clipped at 20 px on angled shelf" --make-todo

# Skip or reset a card
python scripts/tryout.py skip dark-room-presence-and-kinect-bridge --note "no dark room today"
python scripts/tryout.py reset hidden-strip-lights-and-shadow-gap

# Validate all cards
python scripts/tryout.py check

# Export a standalone dark-room checklist
python scripts/tryout.py export-html "%USERPROFILE%\Downloads\lumap visuals\tryouts.html"
```
