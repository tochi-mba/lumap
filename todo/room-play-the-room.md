---
id: room-play-the-room
title: New room effect: Play the room, a bar of light plays your shelves, corners and door like a music box
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/trace.rs, crates/lumap-sources/src/soundscape.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [ledges-that-lean]
added: 2026-12-15
---
Pitch: An upright bar of light crosses the wall like the comb of a music box and plays what it
touches: shelves are long notes, corners are bells, the door is the bass.

The moment: The tune is this room's own. Move the chair, scan again, and the tune has changed.
Stand against the wall and the next time round there is a chord where you are.

How it works: Left to right is time, height is pitch, snapped to a five-note scale so it cannot
sound wrong. Level lines become notes as long as they are, upright ones a quick strum, corners and
peaks bells, at most 24 notes a pass and 3 at once, all on eighth notes. Each touched line lights
in its note's colour and rings out. One pass takes 4 bars. The tune of a scan never changes, so
the whole pass is made once as a sound loop and the bar follows where that loop is being heard,
which keeps light and sound together. If one of the show's songs is playing, the bar keeps its
beat and stays silent. People: a shadow standing still when the bar passes adds its chord to the
next pass, so a camera 1.5 s late does not matter. No camera: the room alone. No scan: the mapped
surfaces' outlines are the notes.

Settings: Pass length (2, 4 or 8 bars, default 4); mood (bright, wistful, strange; default
bright); instrument (music box, marimba, soft bells); volume (0 to 1, default 0.5).

Built from: the edge chains of `crates/lumap-vision/src/trace.rs`, `RoomAnchors`, a loop computed
and cached the way `crates/lumap-sources/src/soundscape.rs` does it, played through
`crates/lumap-sources/src/audio/mixer.rs`.

Hard part: Making it a tune and not a spill. Keep the best-scored lines, repeat the first bar's
shape in the third, always end on the home note. Try the rule on the saved scans by ear before
drawing anything.

Done when: The same scan always gives the same notes and two scans give different ones (tests); in
a recording the bar and its notes are within 50 ms.

Size: medium. Wow: 5.
