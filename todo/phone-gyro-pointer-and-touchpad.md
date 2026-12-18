---
id: phone-gyro-pointer-and-touchpad
title: Phone Remote gyroscope air-mouse pointer with dark-room touchpad fallback
status: open
priority: 1
area: control
files: [crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/types.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote.css, crates/lumap-control/assets, crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/live_camera_osc.rs, tests/remote]
depends: []
added: 2026-12-18
---
Mobile browsers expose gyroscope angular velocity (`DeviceMotionEvent.rotationRate`) and orientation deltas (`DeviceOrientationEvent`) over HTTPS, and lumap already runs a built-in HTTPS `SecureDoor` (`state.secure_port`). Turning the Phone Remote into a real room laser pointer lets anyone aim at walls, hover items, open contextual spatial menus, trigger Wall Action Buttons, or Grab & Snap pieces across surfaces with zero controller hardware -- while automatically offering a dark-room Touchpad fallback over plain HTTP or desktop browsers so it never hits a dead end.

**What to build & every edge case to handle:**

1. **Sensor fusion & orientation safety (`remote-pointer.js`):**
   - Prefer `DeviceMotionEvent.rotationRate` (`alpha`, `beta`, `gamma` angular velocity in deg/s) integrated smoothly over frame `dt`, falling back to `DeviceOrientationEvent` (`alpha`/`gamma`/`beta` wrap-safe shortest-angle deltas) when `rotationRate` is unavailable. Using gyro angular velocity keeps aiming immune to magnetometer drift near desks, speakers, and steel frames.
   - Remap axes by `screen.orientation.angle` (0, 90, 180, 270) and project through a pitch-clamped local frame (`yaw`/`pitch` incremental delta rather than raw Euler gimbal angles) so lying in bed aiming at the ceiling or tilting the phone sideways never causes gimbal-lock flips.
   - Include a one-tap **Recenter** action (`R` / button) that snaps `(x, y)` to the center of the user's current active wall/canvas.

2. **HTTPS & iOS permission UX:**
   - Reuse lumap's existing `state.secure_port` (`SecureDoor`). When opened over plain HTTP (`!isSecureContext && state.secure_port`), show a calm, single-line pill `"Open secure page for gyro aiming"` (`https://<hostname>:<secure_port>/`), while **Touchpad mode** works immediately on plain HTTP and desktop browsers.
   - On iOS 13+ Safari over HTTPS where `DeviceMotionEvent.requestPermission` / `DeviceOrientationEvent.requestPermission` is a function, trigger permission strictly inside the user's direct click/tap gesture on `"Enable Gyro Aim"` -- never on page load. If denied or unsupported, explain in plain English (`"Motion permission blocked in browser settings - using Touchpad mode"`) and keep Touchpad working seamlessly.

3. **Zero-glare OLED dark-room pointer pad (`remote.html`, `remote.css`, `remote-pointer.js`):**
   - Dark-room `#050507` OLED-friendly pointer surface showing faint proportional miniature outlines of mapped room surfaces, a glowing reticle showing which wall the beam currently hits, and a live hovered target pill (`"Clock - Left Wall"` or `"Empty wall - Desk"`).
   - Default to **Hold-to-Point** (press and hold on the pad to steer the room beam; releasing parks the cursor cleanly so putting the phone down never flings widgets across walls), with an explicit **Lock Beam** toggle for effortless one-handed clicking.
   - Thumb-zone action buttons (`>= 48x48` px, high contrast without blinding glare): **Select / Menu**, **Grab & Move**, **Quick Pin**, and **Recenter**.
   - Compact `Pointer feel` disclosure: preset curve chips (`Steady`, `Balanced`, `Snappy`), deadzone slider, invert-Y toggle, and **Dynamic Pointer Sound** toggle.

4. **Auto-sleep, pocket safety & Grab settlement:**
   - Automatically park the beam, settle/commit any active Grab & Snap item safely onto its last valid snapped surface (never dropping it mid-void), and pause network packets on any of: `document.visibilityState === 'hidden'`, page blur, face-down orientation flip (`accel z` / `beta` threshold), or 10 s of stillness.

5. **30 Hz coalesced monotonic transport & unified backend (`lumap-control` + `lumap-session`):**
   - Add `POST /api/pointer/phone` accepting `{ client_id, seq, mode, dx, dy, abs_x, abs_y, active, action }`, coalesced client-side via `requestAnimationFrame` / 33 ms timer (~30 Hz max, flush-on-release so clicks/drops never coalesce away).
   - Backend drops stale out-of-order packets (`seq <= last_seq` per `client_id`) and merges pointer deltas/coordinates directly into lumap's unified room pointer, driving Grab & Snap, Spatial Item Menu hover/selection, Wall Action Buttons, Dynamic Gyro Spatial Audio (`GyroAudioConfig`, sweeping room speakers as you aim around the room), and Vision OSC `/lumap/pad/<id>/point` for Unity/Spout devs.
   - Support up to 4 simultaneous phone pointers (`slot 0..3`, distinct reticle tint + `GrabLock` ownership so two phones cannot rip the same widget mid-drag).

6. **Haptics, Roles & Desktop Visibility (`lumap-app`):**
   - Fire short `navigator.vibrate` pulses on Android for wall boundary crossing (`SnapChanged`), Grab start, and Radial Menu slice hover (with a quiet toggle in `Pointer feel`).
   - Enforce remote roles: `Full` and `Room` can steer and manipulate walls/menus; `Guest` only steers in Game Mode when active.
   - Surface connected phone pointers (name/slot, mode `Gyro` / `Touchpad`, active state) inside the desktop `Controllers & Pointer` panel.
   - Cover gyro math, orientation remapping, stale `seq` rejection, Touchpad fallback, iOS permission gating, auto-sleep settlement, and role enforcement in `tests/remote/pointer.test.mjs` and Rust unit tests.
