---
id: light-gallery-night
title: Light: Gallery Night, museum spotlights on your own things, each with a label
status: open
priority: 2
area: library
files: [crates/lumap-session/src/scan/text_bands.rs, crates/lumap-core/src/ambient/zones.rs, crates/lumap-sources/src/widget/words.rs, crates/lumap-sources/src/live_input/os.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
Kind: scenery. Goes on: several surfaces (the objects you mapped), through the whole projector.

Pitch: The room goes dark and museum spotlights come up on your own things one by one, each with a
small label beside it.

The moment: A neat card next to the toaster reads "Object, 2019. Steel, crumbs. On loan from the
kitchen."

How it works: Each mapped object gets a warm scallop of light from above, as from a picture lamp,
and plain white light on itself so its real colours show. The spotlight moves on every 20 seconds
or at the controller's button, with the others left at a low glow. The label sits on the nearest
sharp, even piece of wall. You type labels; until you do, it picks from 30 deadpan lines that ship
with lumap. The second thing to notice: ask for it and the companion's voice reads the card like
an audio guide. No scan: labels sit just right of each surface. Nobody there: it tours by itself.

Settings: `Stay on each` (5 s to always all, default 20 s); `Labels` (off / mine / deadpan,
default deadpan); `Others dimmed to` (0 to 60 %, default 12); `Lamp` (warm / neutral, default
warm).

Built from: surfaces in project order; `suggest_text_bands` in
`crates/lumap-session/src/scan/text_bands.rs`; `lay_out` in
`crates/lumap-core/src/ambient/zones.rs`; Inter through
`crates/lumap-sources/src/widget/words.rs`; `speak_text` in
`crates/lumap-sources/src/live_input/os.rs`.

Hard part: Label text small enough to look like a label is too small for a soft projector. Never
go under the size from Last Line You Can Read (or 28 px), keep it to two short lines, and drop the
label where no sharp place is within reach rather than show mush.

Done when: the demo show with three surfaces renders three scallops and three labels that overlap
no surface; on the rig, guests walk along it reading.

Size: medium. Wow: 5.
