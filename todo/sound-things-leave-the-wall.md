---
id: sound-things-leave-the-wall
title: "Things walk off the wall and you hear them go round behind you"
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/room_sound.rs, crates/lumap-session/src/state/ambient_recipes.rs, crates/lumap-sources/src/ambient_sound.rs]
depends: [sound-comes-from-where-it-is, sound-weather-all-round, creatures-one-mind-roads-and-cover]
added: 2026-12-15
---
Why: light only reaches one wall. Sound reaches the whole room. When the steps go on behind you after the
cat has left the picture, the room itself has a cat in it.

What, each on its own switch in the Ambient scene, all off in quiet hours:
1. *It went round.* A creature that leaves the picture on the right is heard padding behind the seat and
   comes back in on the left, at the moment the sound gets there. Its own walking speed, from the size of
   the room; never in two places (`creatures-one-mind-roads-and-cover` decides where it is).
2. *Something passes over.* Geese, or a far train, cross from behind you to the wall, and then their
   shadows cross the picture.
3. *Upstairs.* Very quiet, a few times an evening: steps on a floor above, a door far off, a piano three
   rooms away. No picture. Never after the quiet hour starts.
4. *Look there.* Before a big moment a small sound plays on the side where it will happen, so people turn
   in time. For shows as well: a cue can carry it.
5. *The room listens.* Clap, and a ripple starts at the side the clap came from (needs the microphone of
   `sound-delay-that-measures-itself`, opened only if this is switched on, and said on screen).

With two speakers: 1 becomes "fades out right, silence, fades in left", 2 and 3 play dull and quiet, 4
works as it is. Nothing is skipped without a word.

Not scary by accident: no steps behind people by default when the scene is Focus or a child's room; the
names say what will happen.

Done when: a test follows a creature once round and its sound and picture agree at both edges within
0.1 s; every one of the five can be tried from its row with *Play it once*; heard once in the real room,
with notes.
Size: medium. Value: 5. Sure: 3.
