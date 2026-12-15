---
id: freeze-after-telling-the-companion
title: lumap froze about a minute after a message to the companion; the cause is not proven
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/frame.rs, crates/lumap-session/src/watchdog.rs, crates/lumap-sources/src/live_input/gamepad/mod.rs]
depends: []
added: 2026-12-15
---
Rig, 2026-12-15, lumap 0.14.0. Last log line 03:21:24 'Told the companion. The Co-Pilot will answer'; last autosave 03:22:11, so the main thread was alive then; Windows recorded AppHangB1 at 03:22:50. No panic, no dump, no GPU reset in the System log. A show with about 45 sources was open, companion on with speech, two controllers, one switched off at 03:15. Two things were mended from it: controller commands no longer block the frame loop on the helper's pipe (a possible cause, not shown to be this one), and a frame that goes on for 5 s now logs 'lumap has stopped answering: ... in <part>'. A hang inside the graphics driver after the frame is not covered by that line. Next: when it happens again, read that line first. Done: the part is known and mended, or it has not come back in a month of use.
