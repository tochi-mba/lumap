---
id: lost-device-on-the-real-rig
title: Watch a real graphics device loss on the Windows rig
status: open
priority: 1
area: render
files: [crates/lumap-session/src/recover/lost.rs]
depends: []
added: 2026-12-21
---
Hardware check, owner's rig (2026-12-21). The lost-device restart was never seen on real hardware; CI cannot cause one. Force a driver reset on the rig (for example dxcap -forcetdr) with a show live and confirm the callback fires, lumap starts again with the show and its projector windows, and the cap holds. Decide what the wall should show while waiting or after the cap (today: the frozen picture, then the desktop): hiding the projector windows is possible from the UI thread. Rebuilding the device in place needs eframe support.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
