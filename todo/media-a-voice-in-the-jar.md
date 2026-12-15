---
id: media-a-voice-in-the-jar
title: Project Media: A voice in the jar, cover the thing that glows and hear who left a message
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/audio/mixer.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life, assistant-never-sees-private-pictures, media-flick-it-at-the-wall]
added: 2026-12-15
---
Pitch: Say something into the phone, pick a real thing in the room, and it glows until someone
covers it with a hand and hears you.

The moment: A guest puts a hand over the mug on the shelf and a friend who could not come wishes
them happy birthday.

How it works: Record up to 30 seconds on the phone's secure page or the laptop's microphone, then
click an object in the wall photo. Its outline breathes with light. When that object is covered,
and the space round it is not, the sound plays and a ribbon of light rises from it, as wide as the
voice is loud. The second thing you notice: the glow is dimmer after each listening, and after the
last one a spark flies off and the jar is empty. No camera: a controller button or a click opens
it. No scan: you draw an oval. Music dips while it speaks. No people: it glows. Kept: the sound
file, with the show, until it is empty or removed. It is never turned into text: the browser's
speech recognition can send sound to the browser's maker, so it is not used.

Settings: Can be heard 1 time, 3 times, always (3); Opens: by hand, when someone comes in, on a
date (by hand); Loudness 0 to 100 % (70); Glow colour (amber).

Built from: `wand::pick`, `Seen::shadows`, `MixedAudioOut` in
`crates/lumap-sources/src/audio/mixer.rs`, the secure page in `crates/lumap-control/src/web/tls/`.

Hard part: Someone walking past covers the mug too. Ask for the object dark and most of the ring
round it still lit, for half a second.

Done when: a test plays a hand over the object (opens) and a body crossing (does not); a heard-out
jar's file is gone from the disk.

Size: medium. Wow: 5.
