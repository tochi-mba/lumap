---
updated: 2026-12-15
related: [show-maker.md, self-running-list.md]
---
# Music

Add songs, and let the cues keep time with them.

The **Music** card on Show holds the show's songs in playing order (mp3, flac, wav, m4a, aac,
ogg, opus, wma, aiff). *Add songs* (or drop the files on the window), click a song to move it
up or down or remove it, and set the
**Crossfade**: how long one song takes to fade into the next. *Play music* plays them without
the cues, to hear the order and the fades. GO on the first cue starts the music; a GO on any
cue of a list that runs itself moves the music to that cue's place, so the two stay together.
lumap listens for where the sound really is and makes the cues wait when a song starts late, so
pictures land on the beat they were made for.

Songs are played by `ffplay`, which comes with ffmpeg and is looked for beside the ffmpeg lumap
uses (`LUMAP_FFPLAY` names another). The check before going live says when it is missing or a
song's file has gone. Song files are stored in the project as paths, like media.

If the show moves at half or twice the speed you hear, the tempo was heard wrong. Right-click the
song and choose *Halve its tempo* or *Double its tempo*.
