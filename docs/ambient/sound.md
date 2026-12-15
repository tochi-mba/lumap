---
updated: 2026-12-15
related: [pieces.md, ../perform/music.md]
---
# Ambient sound

Give a piece a sound that comes from where it is on the wall.

**Sound.** A piece can make a sound (birdsong on the window light, a pet's footsteps, rain on
the hallway). It is heard from where the piece is: more in the left speaker for a piece on
the left, and quieter and duller the farther away it is, so a bird down the hallway sounds
far off. A sound can follow a track (where a character is at each moment of its film), so it
moves with what is seen and goes muffled while the character is behind a door. This is called
**spatial sound**. *Near to far* on a piece sets the distance by hand: 0 is close to the wall, 1 is
quiet and muffled.

lumap has six sounds of its own, such as *Rain on the window* and *Night garden*. A **drone** is one
long, steady note under everything else; the *Tanpura drone* is the sound of the tanpura, an Indian
string instrument.

Sounds play while the scene is up and stop when a show takes over. *Ambient sound* in the top bar and on
the show-mode screen (the `M` key, `/ambient/sound`) mutes or hears them all at once;
*Ambient sound level* sets how loud. In the Ambient workspace, each piece has a
**Customize** button that opens a drawer under it: its own style (*Piece style*), whether it
is a *Backdrop* that dims behind clocks and banners, and its sound (pick an audio file, set
the piece's level and near-to-far distance (`depth`), attach or clear a spatial JSON track,
and preview the sound once). **Settings** beside it shows what the piece shows in the panel
on the right; *Back to Ambient* there returns to the room lamp. The phone remote also surfaces ambient sound mute and level controls whenever pieces have
sound. Each sound is made ready once with ffmpeg the first time
it plays (a few seconds), into the computer's temporary folder.
