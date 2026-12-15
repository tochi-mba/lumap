---
id: look-written-in-the-steam
title: New look: Written in the steam, a finger nobody has writes your message
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: The panel is fogged glass, and an invisible finger writes a message on it.

The moment: The finger stops after the first name. It draws a heart. Then it writes yours.

How it works: A soft pale mist fills the surface to its real edges. Letters appear stroke by
stroke at the speed of a hand, as clear dark lines, with a bead of water at the finger. Drops
gather at the bottom of strokes and run down, cutting thin trails. The mist creeps back over a few
minutes and the message is written again. With music each letter begins on a beat. With no text
set it draws hearts, a smile and a flower.

Settings: words (`text`, up to 40 letters, default none, which draws hearts); how fast the mist
returns (1 to 15 minutes, default 4, the dial); mist tint (default cool white); Move with the
music (off).

Built from: a `text` field as `SourceKind::Room` has, a baked layer holding when each stroke pixel
is drawn, strokes like `digit_strokes` in `timepiece/mod.rs` with a small alphabet of our own.

Hard part: there is no single-line alphabet in the repository, and revealing a normal font from
left to right looks fake. Draw one by hand: 26 letters and ten digits as short curves, accents
later. Long messages shrink, so wrap to the surface and refuse more text once strokes would fall
under 4 projector pixels.

Done when: a test shows letters appear in writing order and nothing clears before the finger
arrives; "Sam + Alex" is read from across the room by someone not told.

Cost: light. A still mist, a comparison per pixel, and a few drops.

Size: medium. Wow: 5.
