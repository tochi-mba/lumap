---
id: remote-secure-context-wake-voice
title: Phone remote: keep the screen awake and offer hold-to-talk over the LAN (needs a secure context)
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/assets/remote.js, crates/lumap-control/assets/remote-ask.js, docs/manual.md]
depends: []
added: 2026-12-14
---
The phone remote is served over plain HTTP on the LAN. Browsers only give a page the Screen Wake Lock API, speech recognition and the ambient light sensor in a secure context (https or localhost), so on a real phone over Wi-Fi the page cannot hold the screen awake, the Ask tab's Hold to talk button stays hidden, and /api/light is never fed. The code for all three is in remote.js and remote-ask.js and is tested (tests/remote), it just never gets the APIs on a phone. docs/manual.md says so under Phone remote.

Wanted, one of:
- Serve the remote over HTTPS as well (a certificate made at first run and kept beside the settings; the QR link then points at https). Phones will show a certificate warning once; say what to tap in the manual. Weigh the new dependency (cargo-deny runs on CI) and keep platform code in lumap-control::platform.
- Or, for the screen alone, a fallback that works over HTTP: a short silent looping video started on the first tap (what NoSleep.js does), stopped when the page is hidden. Must be checked on a real Android phone and a real iPhone, not only in a test.

Done looks like: on a phone that opened the QR link over Wi-Fi the screen stays on while the remote is in front, checked on the rig's phone; if HTTPS is chosen, Hold to talk appears on the Ask tab; the manual's paragraph about what plain HTTP cannot do is rewritten to the new truth; Rust tests for whatever the server gained.
