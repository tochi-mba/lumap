---
id: phone-cast-media-links-and-flick-to-wall
title: Phone Remote media/link casting with Aim-and-Flick, direct surface pick, and customizable Surface Drop Rules
status: open
priority: 1
area: control
files: [crates/lumap-core/src, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/types.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote.css, crates/lumap-control/assets, crates/lumap-session/src/state, crates/lumap-session/src/state/ambient_room.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs, tests/remote]
depends: [phone-gyro-pointer-and-touchpad, phone-wall-inventory-and-item-menu, spatial-widget-and-media-controls]
added: 2026-12-18
---
Once a room has mapped walls, users naturally want to throw a photo, video clip, quick note, or web link from their phone straight onto a wall -- either by aiming their phone at that wall and flicking it up onto the projector, or by simply picking the wall by name when sitting across the room. And when a wall already has a clock, follower screen, or widget running on it, what happens next should follow clear, user-customizable **Surface Drop Rules** rather than silently clobbering important room state.

**What to build & every edge case to handle:**

1. **Two first-class ways to send to any surface (`remote-cast.js`, `remote.html`):**
   - **Direct Pick mode (Zero aiming required):** Pick or paste a Photo, Video, Link (`http://` / `https://`), or Note -> tap a wall chip or Mini Room Map tile (`"Living Wall"`, `"Desk"`, `"Kitchen"`) to cast immediately with preview of what currently sits on that wall.
   - **Aim & Flick ("Throw to Wall") mode:** While Phone Gyro Pointer or Touchpad aim highlights a surface (`"Destination: Bedroom Wall"`), the user can either flick the staged card upward (`dy < -90 px` with upward velocity, target surface **locked at `touchstart`** so wrist wobble mid-swipe never throws onto the wrong wall) OR tap the large thumb button **"Send to Bedroom Wall"**.
   - **Kinesthetic feedback:** Subtle card launch motion (`prefers-reduced-motion` fades cleanly instead), Android micro-haptic buzz, and a subtle spatial *whoosh-land* audio cue emitted from the destination wall's physical audio position.

2. **Supported cast payloads & upload safety (`crates/lumap-control` + `lumap-session`):**
   - **Images (`.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`):** Max 25 MB, magic-byte check + sanitized filename, EXIF orientation normalization, automatic fit/SafeMap placement onto target surface.
   - **Videos (`.mp4`, `.mov`, `.webm`, `.mkv`):** Max 250 MB streamed via chunked upload (`POST /api/cast/upload`) with live progress bar, cancel button, and instant wall-anchored spatial audio routing through `room_audio`.
   - **Web Links & Rich Snippets (`http://` / `https://`):** Strict scheme validation (reject `javascript:` / `file:` / local schemes), renders as a crisp dark-room preview card/QR/title tile or hands off directly to a native Web Page surface source when supported.
   - **PWA Share Target hook (best-effort):** Include optional `manifest.webmanifest` metadata so mobile browsers supporting Web Share Target can hand shared links/images into Phone Remote cleanly.
   - **Lifecycle & storage hygiene:** Temporary cast media lives in a per-session sandboxed cache with a 1-tap **"Keep in room"** pin to promote it into a permanent show/room source; unpinned temporary casts clean up cleanly on clear/exit.

3. **Customizable Surface Drop / Cast Rules (`lumap-core/src/cast_rules.rs`):**
   - Persisted in `Project::extra` + `ambient-room.toml` with `#[serde(default)]` and **zero `SCHEMA_VERSION` bump**.
   - Configurable **global default**, **per-surface override**, and **per-existing-widget override** (e.g. *"If target wall has Clock -> Tile Alongside; if target wall has Game -> Ignore / Ask; default -> Replace"*):
     - **`Replace`:** 400 ms smooth crossfade + 5 s Undo toast on phone & desktop.
     - **`TileAlongside` (Split / PiP):** SafeMap finds a balanced split or clean corner Picture-in-Picture so existing widgets (like a Clock or Weather strip) stay unobstructed and legible.
     - **`QueueNext`:** Appends images/videos onto that surface's playback/slideshow queue instead of cutting off what's playing.
     - **`BumpToNeighborWall`:** Automatically shifts the displaced Follower/widget onto the best neighboring visible wall instead of hiding it.
     - **`TemporaryOverlay`:** Shows the cast item briefly (configurable duration or until video ends) then fades smoothly back to the previous piece.
     - **`AskMe`:** Prompts a fast 3-tap thumb chooser on the phone whenever the target wall is occupied.
   - Editable in both the desktop Room Mode inspector/settings card and Phone Remote's **Cast Rules** drawer.

4. **Security, Roles & Edge Cases:**
   - Upload and cast endpoints require `Full` or `Room` role; `Guest` role cannot alter room surfaces or upload media.
   - Reject malformed/oversized uploads with clear plain-English inline recovery (`"Video exceeds 250 MB limit"`), handle SSE disconnect gracefully, keep all JS/CSS external (zero inline scripts/styles), and add comprehensive coverage in `tests/remote/cast.test.mjs` and Rust unit tests.
