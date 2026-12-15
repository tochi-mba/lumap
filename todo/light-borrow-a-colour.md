---
id: light-borrow-a-colour
title: Light: Borrow a Colour, hold up a lemon and the room fills with it
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
Kind: scenery. Goes on: one surface or the whole projector (needs a camera).

Pitch: Hold a lemon up to the wall and the colour runs out of it and floods the room.

The moment: The wall waits, then your lemon, jumper or leaf pours across it from your hand.

How it works: A small white ring waits at the side of the picture. Put something in it and hold it
for a second while the ring closes. Its colour is compared with the bare wall under the same white
light, which cancels the phone's habit of shifting colours. The colour then spreads from the ring
like spilled paint, reaches the door frames last and runs round them. A second object becomes the
second colour, and the two meet with a soft seam you can drag. After a while alone, it drifts
between the last few colours people gave it. No camera: pick the colour on the phone remote. No
scan: it floods evenly outward.

Settings: `Where the ring waits` (left / right / a surface, default right); `Boost` (0 to 100 %,
default 50, since borrowed colours look weak as light); `Keeps` (1 to 5 colours, default 2).

Built from: the live camera in `crates/lumap-sources/src/camera_hub`; `ScanData::white` and `map`;
`RoomFields::edge_dt` for how the flood spreads; the `Solid` source kind for the result.

Hard part: Skin gets measured instead of the lemon. Take the strongest colour in the ring's
middle, ignore what is near the colour at the ring's lower edge (the fingers), and ask again when
it is close to skin or to grey.

Done when: photos of six household things give the right colour name in a test, under warm and
cool camera tints; on the rig, a child goes to fetch things from the kitchen.

Size: medium. Wow: 4.
