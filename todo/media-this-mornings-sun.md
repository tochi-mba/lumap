---
id: media-this-mornings-sun
title: Project Media: This morning's sun crosses your wall again at night
status: open
priority: 3
area: library
files: [crates/lumap-session/src/camera.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/photo.rs, crates/lumap-sources/src/sequence.rs, crates/lumap-core/src/sun.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [look-window-light]
added: 2026-12-15
---
Pitch: At night, the patch of sunlight that crossed your wall this morning crosses it again, in
the same place, in under a minute.

The moment: Eleven at night, curtains shut, and the sun comes in: the real shape of your window,
sliding over the real shelf where it was at breakfast.

How it works: By day the scan's camera takes one picture a minute. lumap keeps only how much
brighter each spot is than the room around it, and takes the middle value of five minutes, so
people walking past leave no trace. At night that light goes back through the scan's map and lands
where it fell. The second thing you notice: the shadow of the plant on the sill crosses too. Grey
day: it plays the sunniest day it has. No scan or no day recorded yet: it draws nothing and says
"Recording. Come back tonight." No music or people needed. Kept: small maps of light, never a
photo, for seven days; roughly 20 MB a day (an estimate).

Settings: Record the daylight (off until switched on); Day: today, or the sunniest this week
(today); Length 20 seconds to real time, twelve hours late (45 seconds); Warmth 0 to 100 % (60).

Built from: `median` in `crates/lumap-session/src/camera.rs`, the scan's photos and maps in
`crates/lumap-session/src/scan/data.rs`, `crates/lumap-vision/src/photo.rs`, the `Sequence` player
in `crates/lumap-sources/src/sequence.rs`, `crates/lumap-core/src/sun.rs` for day and night.

Hard part: Webcams change their own exposure all day. Compare each spot with the rest of the same
picture, never with the last one. If the camera moved since the scan, do not record, and say so. A
USB webcam suits this; a phone will get hot.

Done when: a made-up day with a moving patch, exposure jumps and a person crossing plays back with
the patch within 3 px and no person in any kept map.

Size: medium. Wow: 5.
