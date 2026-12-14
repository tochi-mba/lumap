---
id: remote-phones-stay-awake-and-talk
title: Check on real phones that the remote keeps the screen on and Hold to talk works over https
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote.js, crates/lumap-control/assets/remote-ask.js, docs/manual.md]
depends: [remote-qr-opens-the-secure-page]
added: 2026-12-14
---
Needs the rig's phones; it cannot be done on the fake DOM. On a real Android phone (Chrome) and a real iPhone (Safari): (1) over plain http, open the QR link, tap once, leave the phone longer than its screen timeout: the silent clip in keepAwake (remote.js) must keep the screen on, let it sleep once the page is switched away from, and keep it on again when the page is back. If a phone sleeps anyway, try the clip without muted and with an audible but silent track, then a clip visible on the page. (2) Over https (the secure door, after tapping through the certificate warning once): check window.isSecureContext is true on such a page, that Hold to talk appears on the Ask tab and hears speech, and that the Wake Lock is held (the top bar says Screen stays on). If a browser withholds these from a page whose certificate warning was tapped through, say so in the manual and the task list: the remaining way is a certificate the phone trusts (a profile on the iPhone, a user CA on Android). Fix the manual's Phone remote paragraph to say what is true.
