---
id: phone-trackpad-keyboard-and-cast-flick
title: Phone Trackpad, Couch Keyboard, clipboard drop, and Cast/Flick-to-wall
status: untested
priority: 1
area: remote
gear: [phone, projector]
session: phone-remote-sofa
todos: [screens-phone-trackpad, phone-couch-keyboard-and-clipboard, phone-cast-media-links-and-flick-to-wall]
added: 2026-12-18
last_tested: ""
---

## Setup

- Pair a phone with Full/Owner access and connect the projector (or open Simulated Wall).
- Share a browser or desktop window onto a surface, and enable the opt-in **Phone Trackpad** switch in lumap.

## Steps to try

1. Confirm the **"A phone can move the pointer"** banner appears on the desktop when Phone Trackpad is enabled.
2. On the phone, open Trackpad mode: move the desktop cursor smoothly, two-finger scroll, and test tap-to-click plus 0.5 s drag-release.
3. Open **Couch Keyboard** on the phone: send text, test the 9 quick key pills (arrows, Enter, Esc, Space), and drop a URL via clipboard/inline **Cast URL** pill.
4. Open **Cast / Flick-to-wall**: pick a local photo/short video on the phone (`POST /api/cast/upload`), flick it onto a wall surface, then test the 5-second **Undo** toast and **Keep in room** pinning.

## What good looks like

- Pointer motion feels smooth (~60 Hz) with accurate click/scroll and zero stuck mouse-down drag states.
- Couch keyboard and OS dictation inject text into normal desktop windows cleanly while respecting Windows UIPI boundaries for elevated windows.
- Cast media respects Surface Drop Rules, shows immediately on the target wall surface, and **Undo** reverts cleanly within 5 seconds.

## Edge cases to poke

- Turn off **Phone Trackpad** mid-drag on the phone and verify the desktop mouse button releases cleanly instead of staying stuck down.
- Try uploading a `> 25 MB` image or invalid file type to verify clean rejection without crashing the remote server.
- Send a non-http URL into Cast URL and confirm strict `http`/`https` sanitization rejects `javascript:` or `file:` links.
