---
updated: 2026-12-22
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

lumap listens to a song as soon as you add it, one song after another, and the *Beat & energy* card
under the songs says how far it is ("Listening: 3 of 20"). You need not wait: a song can be played,
moved and taken off meanwhile. When it is done the card shows the song as a picture, the
[song strip](#the-song-strip). While a show is on, or while the editor is locked live, lumap listens
to nothing new; it goes on by itself afterwards.

You can change the list while the show plays in the editor. A change that leaves the song you
hear where it is (moving or removing a later song, the crossfade) keeps it playing without a
break. A change that moves it goes on from the same moment of the show, as a seek does, with the
song that now falls there, and the status bar says so ("Music changed. Continuing with Intro from
0:03 in the show."). When the list now ends before that moment, the music stops and the status bar
says why. A paused show stays paused, and with nothing playing an edit starts nothing.

Tick **React to any music this computer plays** to let audio-reactive looks, locked looks, the
Audio scope, and the Now Playing panel follow whatever Spotify, a browser, or another app plays
through your speakers on Windows. lumap listens only while this is on. The sound is never saved or
sent. A connected game gets its beat and loudness, but only after you press *Listen to other
programs* for it (see [The game kit](../developers/game-kit.md#spatial-audio-and-vision-osc-audio-bus)).
lumap's own songs still take over whenever they play. If an app blocks its sound from being heard
while the volume meter moves, lumap shows *This app does not let its sound be heard* and falls back
to the level meter.

## The song strip

The strip draws one song: the one selected in the list, else the one that plays. With more songs
the whole music is drawn above it.

- **The blocks on top are the song's parts**, each with its name: *Start*, *Quiet*, *Steady*,
  *Rising*, *Big*, *Break*, *End*. The shape of a block says the same as its name: a rising part
  climbs, a break is nearly flat. A block too narrow for its name has its number in the list below.
- **The columns are the bars**, as tall as each is loud.
- **The ticks at the bottom are hits of light**, once a show is made.
- **The line** is where the music is.

Click anywhere to hear the song from there. The parts are also a list of buttons under the strip:
press one to hear it. With the keyboard, the left and right arrows go from part to part and Enter
plays; on the strip itself, hold Shift with an arrow for steps of a second.

**To move where a part begins**, drag its edge between two blocks. It lands on the first beat of a bar. Or press
the part in the list, then *Begin a bar earlier* or *Begin a bar later*. An edge you moved has a small
diamond on it, stays where you put it when lumap listens again or makes the show again, and
*Put the part back* returns it to where lumap heard it.

**When the bars begin on the wrong beat**, play the song and press **This is one** on the first
beat of a bar, or go on tapping along with the beat for a surer answer. The beats lumap heard stay
where they are; only which of them is the first moves. One undo takes back all presses of one go.
A paused song works too: the press counts where the line is. The card says "Not sure where the bar
starts. Tap along for four beats." only when lumap is not sure itself.

**When a song cannot be listened to**, the card names it and says why: the file has moved, it is
broken, or ffmpeg does not start. Put that right and press *Try to listen once more*. Until then
the song still plays if it can, and a show treats it as steady. A song with no clear beat, or one
too short to have parts, says so in place of the blocks.

While the editor is locked live the strip shows the song and where it is, and changes nothing.

## The strip and the Storyboard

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
If the changes come on the wrong beat, the bar was counted wrong: press *This is one* on
[the song strip](#the-song-strip), or count it in three or four there
(see [the show maker](show-maker.md)). A song with no clear beat
changes scene where the music swells or falls.
