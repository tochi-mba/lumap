---
updated: 2026-12-22
related: [pieces.md, ../perform/music.md]
---
# Ambient sound

Give a piece a sound that comes from where it is on the wall.

**Sound.** A piece can make a sound (birdsong on the window light, a pet's footsteps, rain on
the hallway). Where you hear it depends honestly on your connected speaker setup (configured under
*Settings -> Speakers*, which automatically saves profiles per computer):

- **Surround speakers (4.0, 5.1, or 7.1):** Soundscapes, chimes, companion voice, and spatial cues pan smoothly across front, side, and rear speakers around the room (`WAVE_FORMAT_EXTENSIBLE` channel mapping + `<80 Hz` LFE subwoofer crossover). You can also switch on **Spread stereo songs to surround** (*Songs all round*) to fill room speakers softly at `-6 dB` behind you.
- **Stereo speakers or headphones:** Sounds pan left to right across the front and grow quieter and duller the farther away they are down a hallway (`18,000 Hz` down to `1,500 Hz` or muffled to `900 Hz` behind cover). Front-vs-rear speaker panning is not simulated without rear speakers.
- **Mono / Single speaker:** Every sound still plays clearly, centered on your speaker.

Use **"Find my speakers"** in *Settings -> Speakers* (a guided 3-knock wizard) whenever plugging into a new room receiver or swapping L/R cables, ending with a clock-direction chime check round the room. Knocks automatically pause during live shows and quiet hours.

A sound can follow a track (where a character is at each moment of its film), so it
moves with what is seen and goes muffled while the character is behind a door. This is called
**spatial sound**. *Near to far* on a piece sets the distance by hand: 0 is close to the wall, 1 is
quiet and muffled.

**Place a sound by hand.** Pick the piece on the room canvas and press *From here...* under
*Piece sound*. A small picture opens: the wall is the line, the seat is in front of it, and the space
above the line is farther away. Drag the dot sideways along the wall and up to send it away. With
the scene on the wall and its sounds on, you hear it move. The other sounds of the same projector
are the grey dots, each with the name of its piece. Near the middle of the piece the dot stays on
the piece and moves with it from then on; *Back to the piece* does the same. The arrow keys move the
dot too (a tenth at a time with Shift), and *Sound across* and *Sound far away* are the same place
as numbers. One drag is one undo step. A sound cannot be put beside or behind you yet, and one that
follows a track has no dot, because the track says where it is.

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
sound, plus a **Spatial Soundboard** mini-map where you can drag ambient loops onto walls or tap any wall to trigger a one-shot chime from that direction (surfacing accurate panning on **Surround** rigs, left-right panning + depth muffling on **Stereo**, and clear centered playback on **Mono** speakers). Each sound is made ready once with ffmpeg the first time
it plays (a few seconds), into the computer's temporary folder.

Getting a sound ready never holds up the picture. A sound is decoded in the background and
starts a moment later; a song on surround speakers starts the same way while lumap asks how
many channels it has (asked once for each song). Whether ffplay is there is asked once, when
lumap starts. A sound file that hangs ffmpeg is given up after a while and the sound stays
silent. A sound that cannot be decoded says why on the status line, once for each file, and in
the log.

The last moment of a sound is heard whole. When nothing plays any more, lumap lets ffplay play
what it was sent to the end before it closes, waiting at most a few seconds and never holding
up the picture, so a song or the room's last sound is not cut off.

Sound that stops reaching the speakers comes back by itself. When the speakers or headphones
go away during a show (unplugged, or switched off), ffplay can stop taking sound without
closing. After two seconds of that lumap stops it, says once on the status line that the sound
stopped reaching the speakers, and starts another a second later, again and again until the
speakers are back. The picture never waits for it, and neither does closing lumap or opening
another show.

The wall loops belong to the show that is open. Opening another show, or starting a new one,
stops the loops the last show was playing; the loops the next show has (its own, or the room's
it takes in) start then. That is the same when the playlist, the demo or a saved spot brings
the next show: its loops start without you touching them.

The wall loops follow the room as they play. A loop that was playing when you go live falls
silent while the show has the room and comes back when the show ends; the room going to sleep,
the evening wind-down, Focus and the ambient sound level change it the same way. Undo and redo
of a loop you placed, moved or removed are heard at once. Moving a loop's surface, or the
output it is on, moves where the loop is heard on the next frame.

A wall loop can play a piece's own sound in any format ffmpeg reads, not only WAV. The sound is
decoded in the background the first time a loop plays it (each file once, however many loops
play it), and its loop is silent until it is ready, then starts by itself; the picture never
waits for it. A loop removed while its sound is being decoded never starts. When the sound
cannot be played, or its file is not there any more, the status line says so once, naming the
file, and that loop stays silent: lumap never plays another sound in its place. Remove the loop
and place it again to try the file again.
