---
id: phone-remote-new-layouts
title: New layouts for the phone remote's Room, guest, photo and bedside screens
status: open
priority: 1
area: control
files: [crates/lumap-control/assets/remote.html]
depends: []
added: 2026-12-21
---
From the audit of 2026-12-21, second half, after phone-remote-is-honest. Room is 17 cards and about 6.5 screens: its first screen becomes scene, lamp, sound, Good night and Send a photo, with the rest behind More. Guests get a welcome with only what works for them now. A photo is previewed before it is sent, to a wall shown by its name. The bedside screen (1 out of 5) becomes readable in the dark and gets a way back. This phone can be named; the companion's question gets Yes and No. Taps of 44 px, landscape, 200 % zoom, two accent colours, plain words (no Deadzone, NDEF, SafeMap, OLED Zero-Blue Dock).

## Docs & ADRs to update

docs/interactive/phone-remote.md, then cargo xtask docs.
