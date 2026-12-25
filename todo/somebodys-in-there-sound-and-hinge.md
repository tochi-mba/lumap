---
id: somebodys-in-there-sound-and-hinge
title: Somebody's in there: the muffled party, the keyhole and the door that opens a crack
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/generator/door.rs]
depends: []
added: 2026-12-21
---
Left from look-somebodys-in-there (2026-12-21). A muffled copy of the song made once with ffmpeg beside it, played behind the door, with murmur and glasses made in code when no music plays; a keyhole glow (a generator cannot read a surface's pins: pass one to a look); party colour changing on each beat (needs a beat count in AudioPulse, every 2 s today); the door opening a crack with fingers round the edge; the light clicking off when the camera sees somebody come close.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## What is wanted

The look *Somebody's in there* (the generator `crates/lumap-sources/src/generator/door.rs`, tests `door_tests.rs`; the grown light `crates/lumap-core/src/behind_door.rs`; design `docs/design/somebodys-in-there.md`) shows light round a closed door. These five additions were left out of the first version. Each stands alone.

## On a real bedroom wall

- The muffled party: with music playing, a dull, bassy copy of the song seems to come from behind the door; with none, a low murmur and now and then a glass. Quiet: well under the room's own music, and off in quiet hours.
- The keyhole: a small warm point of light at the keyhole's place, with a faint beam across the floor side.
- Party colour: the light under the door changes colour on the beat, slowly enough to be calm.
- The crack: now and then the door seems to open a finger's width; brighter light spills, fingers of shadow curl round the edge, and it closes.
- Somebody comes close: the light clicks off, as if they heard you. It comes back when the person leaves.
- Start and end: it fades in over 2 s and out over 2 s; the crack always closes before the look ends.
- Safety: colour changes on the beat are capped at 3 a second (at 180 beats a minute that means every other beat) and are changes of hue, not of brightness; the click-off is a fall, not a flash; no white. The crack must not look like a real person to a child at night: it is off by default in a child's room and in Focus (the same rule sound-things-leave-the-wall uses).
- Frame time: the generator stays inside 8 ms at the door's size; measure with a timed loop over 300 frames before and after (`flash_tests.rs` covers the flashing).
- Tile: the look keeps its name and picture; no new tile.

## UI/UX

- Where: the look's own panel in Design. One switch each, plain names, all with accessible names, addresses and one undo step: *Muffled party behind it*, *Keyhole*, *Colours on the beat*, *Opens a crack now and then*, *Goes dark when somebody comes close* (this one says "needs a camera" and is off without one, with that reason as hover).
- The muffled copy is made once with ffmpeg and kept beside the song: while it is made the switch says "Making the muffled copy..."; if ffmpeg fails: "Could not make the muffled copy. The party stays silent." It never changes the song's own file.
- A person who does not want to be startled can turn each off; none is on by default except the keyhole.
- Live show: all of it is light and sound of the show; nothing of the panel is on the projector; blackout cuts light, and the muffled sound stops with the show's sound.
- Guide: `docs/design/somebodys-in-there.md`. CHANGELOG under Added. The ADR named below.

## Split when taken

Five small tasks, in order of what they need: (1) a beat count in `AudioPulse` and the colour on the beat; (2) the keyhole (a look must be given its surface's pins: decide how, it is the same need other looks will have); (3) the muffled party and the murmur; (4) the crack with fingers; (5) dark when somebody comes close (needs presence from the camera).

## Done looks like

Per part a test through the look as a show uses it: a project file with the switch on, rendered with `lumap render` or the generator's tests, shows the keyhole at the pin's place; the colour changes with a fake pulse's beat count and never more than 3 times a second; a fake presence event turns the light off and its end brings it back.

## Docs & ADRs to update

docs/design/somebodys-in-there.md, and an ADR for the look (homography growth, side cut-outs).
