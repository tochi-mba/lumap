---
id: what-the-wall-gives-back
title: Measure how much red, green and blue every spot of the room gives back
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/room_fields/mod.rs]
depends: []
added: 2026-12-15
---
Groundwork for Fade the Room, Try a Paint and colours that stay true on a coloured wall.
ScanData::photo and RoomFields::albedo_luma are a first version: brightness only, from one photo.

Do: take six more photos at the end of a scan (red, green, blue, white, half grey, black), all
with the same camera exposure or scaled to each other by a part of the picture the projector does
not light, and work out for every projector pixel how much of each colour comes back, with the
room's own light taken off. Save it beside the scan. Cameras and projectors mix colours, so the
three photos of one spot give a 3 x 3 mix and not three separate numbers. Spots that are too dark,
clipped or glossy are marked as unknown, never guessed.

Done when: on the synthetic room with coloured walls the result is within 5 % for matte surfaces,
unknown where it should be, and a saved scan without it still opens.
