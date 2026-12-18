---
id: remote-phones-stay-awake-and-talk
title: Phone screen stays awake over HTTP/HTTPS and Hold to talk works over HTTPS
status: untested
priority: 2
area: remote
gear: [phone]
session: phone-remote-sofa
todos: [remote-phones-stay-awake-and-talk]
added: 2026-12-18
last_tested: ""
---

## Setup

- Start lumap with the Phone Remote enabled on a LAN with both the HTTPS QR code and the plain HTTP fallback link available.
- Prepare a real Android phone (Chrome) and a real iPhone (Safari), each with a short screen timeout (for example 30 seconds or 1 minute) and battery saver turned off.

## Steps to try

1. **Plain HTTP screen awake:** Open the plain `http://` link on Android Chrome and iOS Safari. Verify the top bar reads *Tap once to keep the screen on*, tap once, confirm it changes to *Screen stays on*, and leave the phone untouched longer than its screen timeout.
2. **Plain HTTP background/return:** Switch away from the browser tab or press home, wait past the screen timeout to confirm the screen can sleep normally, then return to the page and confirm it switches back to *Screen stays on* and stays awake.
3. **HTTPS secure door:** Open the `https://` QR link on both phones and tap through the self-signed certificate warning once (Chrome: Advanced -> Proceed; Safari: Show Details -> visit this website).
4. **HTTPS Wake Lock & Hold to talk:** Check whether `window.isSecureContext` is `true` in remote dev tools (or whether the page shows **Hold to talk** on the Ask tab without the *Open the secure page* notice), confirm the top bar reads *Screen stays on*, hold **Hold to talk**, speak a short sentence, verify the text fills the Ask box without auto-sending, and release.

## What good looks like

- On plain HTTP, the silent clip keeps both phones awake after a single tap, lets them sleep when hidden, and resumes when visible again.
- On HTTPS after tapping through the certificate warning, `window.isSecureContext` is `true`, the Wake Lock keeps the screen on, and **Hold to talk** transcribes speech into the Ask input box.
- If a phone browser refuses the Wake Lock over HTTPS, tapping falls back to the silent clip instead of leaving the screen to sleep.

## Edge cases to poke

- Record in `docs/interactive/phone-remote.md` if either Android Chrome or iOS Safari withholds `window.isSecureContext`, Wake Lock, or Speech Recognition on a tapped-through self-signed certificate (the remaining option is a trusted profile on iPhone or a user CA on Android).
- If a phone still sleeps on plain HTTP with the current silent muted clip, test removing `muted` with a silent audio track, then making the clip visibly rendered on the page.
- Put the phone in airplane/offline mode or hide the page while holding **Hold to talk** to verify clean stop behavior and clear toast messages.
