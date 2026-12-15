---
id: creature-copycat
title: New creature: Copycat, it wears whatever part of your room it last sat on
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-sources/src/pet.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---
Pitch: A soft, many-armed thing wears whatever part of your room it last sat on, so a walking
piece of your own poster crosses the bare wall.

The moment: You recognise the pattern sliding over the white wall as your bookshelf. Shine a torch
where it vanished and it blushes and runs.

How it works: The body is six boneless arms and a low dome, melted together from simple shapes,
about 200 pixels across. Its skin is the scan's colour photo, sampled from the place it last
rested, bent a little over the dome. When it moves it keeps the old picture and takes two seconds
to recolour from the edges in. Still, it hides the honest way: it goes dark, all but two slit
eyes, because in a dark room a lit patch is never camouflage. It picks resting places with strong
colour and pattern, reached along roads and under cover, and prefers the dark side of the room
early and the lamp's side late. Loud passages make stripes run over it. A torch, the controller's
light or a hand finds it. With no scan photo it copies the content on the surface beneath. With no
people it keeps moving from hide to hide every few minutes.

Settings: Size, 0.06 to 0.25 of the frame's height (0.15). Boldness, how soon it moves again, 10
seconds to 10 minutes (90 s). Startles, on or off (on).

Built from: `ScanData::photo`, the spot and shadow reports in `crates/lumap-session/src/vision.rs`
(`Seen`), `albedo_luma` and `clutter_keep` in `RoomFields`, shape blending from
`crates/lumap-sources/src/pet.rs`.

Hard part: photo colours thrown back on a wall go grey. Raise the saturation, drop the dark half
to black, and choose resting places by colourfulness, so it always carries something you can name.

Walking away: flat on the wall, right from everywhere.

Done when: a test picks the most colourful of three patches; a still body lights under 1 percent
of its area; in a photo of it crossing plain wall a stranger can say where in the room it came
from.

Size: medium. Wow: 5.
