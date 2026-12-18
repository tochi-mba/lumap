---
id: phone-camera-palette-sampler
title: Phone camera palette sampler ("Match This Object")
status: open
priority: 2
area: light
files: [crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote.css, crates/lumap-control/assets/remote-companion.js, crates/lumap-session/src/state/control.rs, tests/remote]
depends: [light-borrow-a-colour]
added: 2026-12-18
---
Beyond sampling room colour from a fixed webcam, let the user walk up to a vinyl sleeve, lamp, hoodie, painting, or window sunset with their phone, tap **Match object**, and pull a cohesive 3-colour palette (`primary`, `accent`, `shadow`) directly into lumap's Room Edge glow, Room Lamp, and Ambient accent tint.

**What to build & every edge case to handle:**

1. **Live phone camera & seamless HTTP fallback:**
   - When the Phone Remote is served over HTTPS (`window.isSecureContext`), **Match object** opens an inline viewfinder using `navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment' } })` with a centered sampling reticle and a live **Sample** button.
   - When on plain LAN HTTP (or if `getUserMedia` is denied/unavailable), show no broken camera error: render an automatic native `<input type="file" accept="image/*" capture="environment">` photo capture button labeled **Take / pick photo to match** so it works reliably on every iOS and Android phone over home Wi-Fi.
   - Release camera tracks immediately when closing or leaving the sampler so phone battery stays cool.

2. **Clean client-side 3-colour palette extraction:**
   - Downsample the reticle region / snapped frame onto a small hidden `<canvas>` (e.g. `64x64`), cluster pixels cleanly (median-cut or 3-bucket weighted k-means excluding near-clipped white/pure black unless monochrome), and derive:
     - **Primary** (dominant vivid hue, clamped to sane projector saturation),
     - **Accent** (secondary distinct contrast hue for Room Lamp / edge highlights),
     - **Shadow** (deepened low-luminance complement for calm dark-room contrast).
   - Display three interactive colour swatches (`>= 44x44` px) with hex readouts and let the user swap which swatch drives Lamp vs Room Edge vs Ambient tint before applying.

3. **Smooth undoable apply & role/show safety:**
   - Tapping **Apply to room** (or toggling live targets: `Room Lamp`, `Room Edge glow`, `Ambient tint`) sends a typed POST (`/api/room/palette`) restricted to `Full` / `Room` roles, applying one coalesced undoable command (`lumap-session`) with a smooth transition instead of jarring colour snaps.
   - Keep zero raw image uploads required: only the 3 extracted `#rrggbb` colours travel over LAN JSON.
   - Cover palette quantization math, fallback input flow, role restrictions, and DOM swatch updates in `tests/remote/palette-sampler.test.mjs`.
