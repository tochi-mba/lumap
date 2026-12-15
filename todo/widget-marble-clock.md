---
id: widget-marble-clock
title: New widget: Marble clock, the marbles on the shelves are the time
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/physics/balls.rs, crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [ledges-that-lean]
added: 2026-12-15
---
Pitch: Every minute a marble drops, rolls along the real edges of the room and lands on a shelf,
and the marbles lying on the shelves are the time.

The moment: Ten o'clock. All the trays tip at once and the whole hour comes rattling down the
furniture.

How it works: Three shelves are three trays: single minutes, fives, hours. The fifth minute marble
tips its tray and one goes on to the fives; the twelfth five tips that one to the hours. Beside
each tray its count is written large, so it reads at a glance (9, 35, +4). With one long shelf it
is divided in three by small pegs of light. Second thing: a little lift at the door frame carries
the marbles back up, one notch a second. Each marble glints on the beat when music plays. No
people needed; shadows do not move them, because the time must stay right. No scan: three drawn
lines in the surface.

What a guest sees: Balls running along your shelves. Then they work out what they are counting.

Where the information comes from: The computer's clock.

Private: Nothing.

Missing or stale: It cannot go stale. Started at 9:39, the trays are already full to 9:39.

Settings: *Trays* (automatic or pick three ledges); *Marble size*, default a twelfth of the
shortest tray; *Show the numbers*, default on; *Rattle* sound, default off.

Built from: rolling marbles in `crates/lumap-vision/src/physics/balls.rs`, `RoomAnchors::rails`,
`WallClock` in `crates/lumap-sources/src/timepiece/mod.rs`.

Hard part: Physics must never decide the time. The trays are drawn from the clock alone; only the
one marble on its way is simulated, and it is swapped for a tray marble when it arrives or after
eight seconds, whichever is first. Shelves shorter than twelve marbles of 24 pixels use numbers
only.

Done when: A test checks the tray counts for all 720 minutes of a half day from a cold start; at
the hour every marble but the hour's has left within eight seconds.

Size: medium. Wow: 5
