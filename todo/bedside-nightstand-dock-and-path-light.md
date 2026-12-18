---
id: bedside-nightstand-dock-and-path-light
title: Bedside "No-Look" OLED Nightstand Dock and automatic Floor Path Light
status: open
priority: 1
area: ambient
files: [crates/lumap-core/src, crates/lumap-core/src/rules/mod.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote.css, crates/lumap-control/assets, crates/lumap-render/src/scene.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/ambient_night.rs, tests/remote]
depends: [light-last-light, automations-that-end-and-catch-up]
added: 2026-12-18
---
Build a distraction-free **Bedside Nightstand Dock** on the Phone Remote (ultra-dim `#000000` pure black OLED + deep red/amber text with zero blue light at 2 AM) paired with a soft 60-second **Floor / Doorframe Path Light** that can also fire automatically when camera/presence tracking sees you get out of bed.

**What to build & every edge case to handle:**

1. **Ultra-Dim OLED "No-Look" Nightstand Dock (`/dock` or Room Nightstand toggle):**
   - True `#000000` black background, deep muted crimson/amber glyphs (`#8b261d` / `#a35424`), dimmer brightness slider, and a subtle large-print dim clock.
   - **4 giant edge-to-edge thumb quadrant buttons** you can tap half-asleep without reading small labels, with gentle haptic pulse confirmation:
     1. **Wind-Down** (toggles Evening Wind-Down / warms room),
     2. **Mute Room** (silences ambient audio + chimes + companion voice cleanly),
     3. **Path Light (60 s)** (projects a calm low-luminance warm amber glow along configured floor/doorframe surfaces for 60 seconds, then smoothly fades back to sleep),
     4. **Blackout** (guarded by hold-or-double-tap when accidental-tap guard is on, or instant 1-tap toggle configurable in dock settings).
   - **Sunrise Wake control right from bed:** Quick slider/time picker wired directly to `light-last-light` so setting tomorrow's gentle sunrise fade works without reaching for the PC.

2. **60-Second Calm Floor Path Light (`RuleAction::PathLight`):**
   - Add an undoable `PathLight` action (`surfaces`, `duration_secs = 60`, `max_luminance <= 0.12`, `warmth`, `fade_out_secs = 8`) in `lumap-core` + `lumap-session`.
   - Crucially, unlike `SurfaceFlash` (which bright-flashes for alerts), `PathLight` ramps up smoothly over `1.5 s` at ultra-low warm amber brightness along bottom/doorframe surfaces so night vision stays intact, auto-cancels/extends cleanly if triggered again, and restores `Asleep` darkness smoothly via `automations-that-end-and-catch-up`.

3. **Automatic Stand-Up Trigger via Existing IFTTT Rules:**
   - Provide a 1-click preset **"Night stand-up path light"** built cleanly on lumap's existing `RuleTrigger::CameraZone` / `RuleTrigger::Presence` + an `Asleep`-only rule condition guard so standing up during sleep triggers the 60 s Path Light automatically (and never during daytime use!).
   - Surface an honest note in the preset explaining that total-darkness automatic stand-up detection works best with IR-capable cameras / subtle ambient bounce or upcoming Kinect v2 depth tracking, while the giant bedside phone button works in 100% pitch darkness.
   - Cover quad touch actions, blue-light-free dock CSS mode, `PathLight` warm clamp + timed fade-out, and IFTTT rule preset in Rust + `tests/remote/nightstand-dock.test.mjs`.
