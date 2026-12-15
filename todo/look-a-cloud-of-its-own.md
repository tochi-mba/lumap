---
id: look-a-cloud-of-its-own
title: New look: A cloud of its own, one small cloud having a bad day in a picture frame
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: One small cloud lives in the picture frame, and it is having a bad day.

The moment: It rains itself smaller and smaller until it is a wisp, the sun comes out, and it
looks pleased.

How it works: A puffy cloud drifts under the frame's top edge and rains. Water rises along the
real bottom edge and drains away at a corner, and a paper boat floats on it. Lightning glows
inside the cloud, softly, on a beat. As it rains it shrinks, then a short rainbow, then it grows
back. On a shelf the cloud wanders the length; on a round lamp it stays and drips. If the show has
a *Weather forecast* widget with words typed in it, the cloud does the same: snow, fog or a clear
sky.

Settings: mood (drizzle, storm, snow, follow the weather widget; default storm, the dial); speed
(0.5 to 2, default 1); tint (default cool white); Move with the music (on).

Built from: a baked puff moved about, streaks by `Canvas::around`, `configure_project` to read the
widget's `text`, the rings in `nature.rs`.

Hard part: rain is thin lines. Use forty fat short streaks, not four hundred fine ones. A fetched
forecast lives inside the widget and not in the project, so start with typed weather and say so.

Done when: a test shows the water never passes a fifth of the height and the lightning never beats
faster than three a second; renders of the moods.

Cost: light. One puff, forty streaks, a strip of water.

Size: small. Wow: 4.
