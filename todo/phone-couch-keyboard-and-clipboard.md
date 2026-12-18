---
id: phone-couch-keyboard-and-clipboard
title: Couch keyboard, voice dictation input, and 1-tap Clipboard Drop
status: open
priority: 2
area: control
files: [crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets, crates/lumap-session/src/state/control.rs, tests/remote]
depends: [screens-phone-trackpad, phone-cast-media-links-and-flick-to-wall]
added: 2026-12-18
---
Pair the Phone Remote trackpad and cast web/media surfaces with a **Couch Keyboard & 1-Tap Clipboard Drop** so users never have to walk over to their PC keyboard just to search a YouTube video, paste a long URL, or type into a projected search bar.

**What to build & every edge case to handle:**

1. **Native Phone Keyboard + OS Dictation + Quick Navigation Keys:**
   - Collapsible **Keyboard** drawer in the Room/Trackpad panel backed by a real native `<input>` / `<textarea>` so both mobile typing and iOS/Android hardware mic dictation work naturally.
   - Include `>= 44x44` px ergonomic special key pills: `Enter`, `Backspace`, `Tab`, `Esc`, `Space`, and arrow keys, plus a clear target banner showing where text will go (`"Typing into: Active window"` or selected cast/Message Board/Memory Pin target).
   - Batch rapid keystrokes calmly (debounced / length-capped UTF-8 payloads) to prevent jittery flood events on slow Wi-Fi.

2. **Explicit 1-Tap "Send Clipboard" Button:**
   - Add an explicit **Paste & Send Clipboard** button (`navigator.clipboard.readText()` triggered strictly on user tap -- never background polling) with a clear fallback instruction + inline paste box when a mobile browser restricts `clipboard.readText()` over plain LAN HTTP.
   - Detect URLs in dropped clipboard text and offer a subtle `"Cast this URL to a wall instead?"` inline pill when a full `http(s)://` link is detected!

3. **Security, Role Boundaries & Platform Isolation:**
   - Host OS synthetic keyboard injection lives strictly inside `lumap-platforms` (`input_inject.rs`) and routes only when `Full` or `Room` role is authenticated AND **Allow remote keyboard** is opted in (rate-limited per second, blocked for `Guest` role and during `blackout`).
   - Also route cleanly to internal lumap targets (cast URL input, Memory Pin, Message Board, Companion One-Box) without requiring OS-level injection.
   - Add unit + mock-route tests in `tests/remote/couch-keyboard.test.mjs` and Rust role/validation tests.
