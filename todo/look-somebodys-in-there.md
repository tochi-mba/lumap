---
id: look-somebodys-in-there
title: New look: Somebody's in there, light, feet and your own song behind a closed door
status: open
priority: 1
area: library
files: [crates/lumap-core/src/project/ambient_sound.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-sources/src/soundscape.rs, crates/lumap-sources/src/generator/architectural.rs, crates/lumap-vision/src/motion.rs, crates/lumap-session/src/square.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Found by three brainstormers, and one of the cheapest strong effects on the list. Start with the
light and the feet (no scan, no sound). The muffled song comes second.

Pitch: Warm light leaks out all round the door, as if there is a bright room behind it, and feet
go past underneath.

The moment: You know what is behind that door, it is a cupboard, and somebody just walked by in
it.

How it works: The door's face stays black. Light spills outward from its real edges, strongest at
the gap along the floor, falling off softly on the wall. Two foot shadows cross the bottom gap,
pause and go. If the user has put a pin named "keyhole" on the door, a small spot glows there too.
With music there is a party in there: the light pumps with the bass, changes colour each beat, and
many feet shuffle. When the song ends it goes back to one lamp.

Settings: how far it spills (2 to 25 % of the door's width, default 10, the dial); tint (default
lamp yellow); how busy (through speed, 0.5 to 2, default 1); Move with the music (on).

Built from: placing it makes a second surface a little larger than the door, behind it.
`lumap_core::inset::inset` moves sides in; a negative amount would move them out, but it limits
how far a corner may travel by the largest positive amount, so that line needs a small change and
a test. `Surface::pins` for the keyhole, `Canvas::border` for the falloff.

Hard part: the light has to fall outside the mapped door, on a wall that may hold a light switch
or a shelf. Let each side's spill be masked off, and fade to nothing before the grown surface
ends.

Done when: a render shows true black over the whole door face and light only outside it; undo
removes the grown surface in one step.

Cost: light. Only the band round the door is lit, from one baked falloff.

Size: medium. Wow: 5.

Also asked for as "Someone's In There" (creatures 3d), to fold in:

Pitch: Your closed door, or cupboard, is open a crack: light spills through the gap, feet pass
behind it, and your song is playing in there, muffled.

The moment: The gap widens by a hand's breadth and the music gets clear. Four fingers curl round
the edge, somebody looks out at you, and the door quietly closes.

How it works: On a mapped door a warm line of light runs down the latch side and along the bottom,
4 to 14 pixels wide, with its spill fading over the frame beside it. Shadows of feet cross the
bottom line, stop, and go on. To open, the door's own photo is drawn a few centimetres narrower,
hinged at the far side, and the strip it leaves is bright. Nothing beyond 4 cm of gap is ever
shown, so the mind fills in the room. The sound is two versions of the same song, one muffled,
faded one into the other as the gap moves. People moving about make whoever it is go quiet. Late
in the evening the light goes out with a click. With no music there is a murmur and clinking
glasses made in code. With no scan photo the door does not swing; only the line of light, the feet
and the fingers are used.

Hard part: the sound. The muffled copy must run in step with the song. Make it once with ffmpeg
beside the song, start both together in the mixer, and only ever move their levels.

Walking away: the light lies on the door's own edge and the gap is 4 cm deep, so it holds from
anywhere in the room.

Also asked for as "Party Next Door" (patterns solids), to fold in:

Kind: scenery. Goes on: one surface (a real door).

Pitch: Light leaks round the edges of your shut door, and now and then the shadow of feet crosses
the gap at the bottom.

The moment: Someone opens the door to see who is in there.

How it works: The door itself stays black. A thin bright line runs along its real edges, strongest
at the floor, with a short soft spill on the frame. What is behind it changes the light: a quiet
lamp, a television (slow colour changes, under two a second), or a party, where the light moves
with the song that is playing as though the band were in there. Feet cross every one to three
minutes, one way, then back later. With the camera on, the light next door clicks off when you
come close, and comes back when you leave. No music: the party falls back to the lamp. No camera:
nobody in there ever notices you.

Hard part: The line must lie on the real gap to within a few pixels. Offer "Square to the object"
(`crates/lumap-session/src/square.rs`) when the tile is dropped on a surface, and give each side
its own nudge.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-look-somebodys-in-there.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
