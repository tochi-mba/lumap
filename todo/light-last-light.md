---
id: light-last-light
title: Light: Last Light, a sunset climbs the wall and runs backwards to wake you
status: open
priority: 2
area: library
files: [crates/lumap-core/src/sun.rs, crates/lumap-core/src/project/ambient.rs, crates/lumap-core/src/presence.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
Kind: scenery. Goes on: the whole projector (best with a scan).

Pitch: A sunset climbs your real wall, the shadow rising from the floor, until only the top of the
wardrobe still holds a line of orange, and then that goes out and it is bedtime.

The moment: The last glowing thing in the room is the top edge of the door frame.

How it works: This is the light that follows the hour. By day it is a plain soft wash, cooler at
noon and warmer later. In the last part of the evening a soft shadow line rises from the bottom of
the picture over the time you choose, the light above it turning gold, rose, then red. Ledges and
the tops of things catch light a little longer than the wall round them, like peaks at dusk.
Through the night only one small amber glow is left, low down or on the light switch if you mapped
it. At waking time it runs the other way: first light touches the highest edge and slides down. No
scan: the line climbs a plain wall. If nobody has been in the room for half an hour it starts
early.

Settings: `Bedtime` (clock time, default 23:00, or real sunset); `Takes` (5 to 90 min, default
30); `Wake me` (off or clock time, default off); `Night glow` (0 to 15 %, default 5).

Built from: `RoomFields::anchors.ledges` and `relief`; `crates/lumap-core/src/sun.rs`; `Hours` in
`crates/lumap-core/src/project/ambient.rs`; `crates/lumap-core/src/presence.rs`.

Hard part: Dim deep red turns to mud on a cheap projector. Make it dimmer by shrinking the lit
area, not by lowering the light: the last minutes are a few bright ledges on black.

Done when: in a test with two ledges the lit area only ever shrinks, the upper ledge outlasts the
wall around it, and the picture is fully black at the end but for the night glow.

Size: medium. Wow: 4.
