---
updated: 2026-12-20
related: [show-maker.md, self-running-list.md, go-live.md]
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

You can change the list while the show plays in the editor. A change that leaves the song you
hear where it is (moving or removing a later song, the crossfade) keeps it playing without a
break. A change that moves it goes on from the same moment of the show, as a seek does, with the
song that now falls there, and the status bar says so ("Music changed. Continuing with Intro from
0:03 in the show."). When the list now ends before that moment, the music stops and the status bar
says why. A paused show stays paused, and with nothing playing an edit starts nothing.

Tick **React to any music this computer plays** to let audio-reactive looks, locked looks, the
Audio scope, and the Now Playing panel follow whatever Spotify, a browser, or another app plays
through your speakers on Windows (lumap listens only while this is on, and the sound is never
saved or sent). lumap's own songs still take over whenever they play. If an app blocks its
sound from being heard while the volume meter moves, lumap shows *This app does not let its
sound be heard* and falls back to the level meter.

## The song strip and the Storyboard

On the [Storyboard](cues.md#the-storyboard) the song strip of the *Beat & energy* card and the
moment cards stay in step: click or drag along the strip and the show goes to that point of the
song, the moment that is on there becomes the current card, and the Practice wall shows it. In the
cue list the strip only plays the music from there, so you can listen without moving the cues.

## Audio and video sync

While soundtrack audio plays and is healthy, its playback clock drives cues, surface videos, and
beat-locked visuals (targeting `<= 20 ms` drift over long shows without accumulating frame-time
error). On `GO` or a cue jump, active cue videos pre-warm together behind a bounded `2.0 s`
pre-roll barrier (*Syncing audio & video...*) so audio and surface films start together on frame 0.

Two sync modes are available (stored per show with no file-format change). Choose one under
**Audio and video sync** on the Music card, beside the crossfade, once the show has a song; it is
one undo step, and while the show is locked live it waits for the unlock:

- **Keep audio and video locked (wait on buffer)** (default): if audio buffers or stalls, the show
  clock, videos, cues, and beat-locked visuals wait (*Waiting for audio...*), for `8 s` at most: a
  song whose player has gone silent does not hold the show for ever. After that the show plays on
  by the clock (*Playing on without the music.*) and says why. When the song plays again it is
  moved to where the show has got to, so the show, the videos and the cues never jump back to
  where the music stopped, and from then on the show follows the song again. If any active cue
  video stalls past a short `120 ms` grace window, audio soft-pauses with a `12 ms` micro-fade to
  avoid pops and waits (`Waiting for <source>...`) until the decoder catches up, up to an `8 s`
  safety cap so a broken file reports an error instead of deadlocking the show.
- **Never pause audio (live DJ)**: audio keeps playing smoothly if a video stalls, and the video
  re-seeks to the live audio position when it recovers.

Songs are played by `ffplay`, which comes with ffmpeg and is looked for beside the ffmpeg lumap
uses (`LUMAP_FFPLAY` names another). The check before going live says when it is missing or a
song's file has gone. Song files are stored in the project as paths, like media.

If the show moves at half or twice the speed you hear, the tempo was heard wrong. Right-click the
song and choose *Halve its tempo* or *Double its tempo*.
If the changes come on the wrong beat, the bar was counted wrong: the Beat & energy card counts it
in three or four and moves bar 1 (see [the show maker](show-maker.md)). A song with no clear beat
changes scene where the music swells or falls.
