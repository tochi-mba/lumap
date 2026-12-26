---
updated: 2026-12-22
related: [show-maker.md, self-running-list.md, go-live.md]
---
# Music

Add songs, and let the cues keep time with them.

## Before you start

- Song files on this computer: mp3, flac, wav, m4a and others.
- ffmpeg and ffplay, which the Windows installer brings. See
  [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from).

## Add songs

1. Open **Perform**, then the **Show** tab on the right.
2. On the **Music** card, press **Add songs** and pick your files. You can also drop them on the window.
3. Drag a song by its dots to change the order. **Remove** takes out the one you clicked.
4. Set **Crossfade**: how long one song takes to fade into the next.
5. Press **Play music** to hear the songs without the cues.
6. Press **GO**. The first cue starts the music.

You should see the song as a picture on the **Beat & energy** card once lumap has listened to it.
lumap starts to listen when you add a song. "Listening: 3 of 20" says how far it is. You need not wait: a
song plays meanwhile, though reordering and removing songs wait until listening finishes (*Wait until lumap
has listened to the songs*). While a show is on, lumap listens to nothing new.

In [a list that runs itself](self-running-list.md), a GO on any cue moves the music to that cue's place, so
the two stay together. You can change the songs while the show plays: it goes on from the same moment.

## Fix the tempo

lumap hears how fast a song is and where its bars begin. If it heard wrong:

| What you see | What to do |
|---|---|
| The show moves at twice the speed of the song | Press **x0.5** |
| The show moves at half the speed | Press **x2** |
| The speed is wrong in another way | Press **Tap BPM** along with the beat, four times or more |
| The changes come on the wrong beat | Play the song and press **This is one** on the first beat of a bar |
| The song counts in three, like a waltz | Choose *3/4* |

Then press **Rebuild show**, so that a made show follows. The first two are also in the menu when you
right-click a song: **Halve its tempo** and **Double its tempo**. What a beat, a bar and BPM are is in
[The show maker](show-maker.md#how-the-show-maker-chooses).

## Follow music from another app

1. On the **Music** card, tick **React to any music this computer plays**.
2. Play music in Spotify, a browser or any other app.

Looks that move with sound now follow it. This works on Windows. lumap listens only while this is on, and the
sound is never saved or sent. lumap's own songs come first when they play.

Some apps do not let their sound be heard. lumap says so, and follows only how loud it is.

## The song strip

The strip on the **Beat & energy** card draws one song: the one you selected, else the one that plays.

- **The blocks on top are the song's parts:** *Start*, *Quiet*, *Steady*, *Rising*, *Big*, *Break* and "End".
- **The columns are the bars**, as tall as each is loud.
- **The ticks at the bottom are hits of light**, once a show is made.
- **The line** is where the music is.

Click anywhere to hear the song from there. In the [Storyboard](cues.md#the-storyboard) the whole show goes
there, cues and all. The parts are also buttons under the strip. With the keyboard, `Left` and `Right` pick a
part and `Enter` plays it.

### Move an edge

**To move where a part begins**:

1. Click the part in the list under the strip.
2. Press **Begin a bar earlier** or **Begin a bar later**. Or drag the edge between two blocks.

The edge stays where you put it, also when lumap listens again. **Put the part back** undoes it.

While the show is live, the strip shows the song and changes nothing.

## Audio and video sync

When a film or a song is late, one has to wait for the other. **Audio and video sync**, on the **Music**
card, says which. You see it once the show has a song.

- **Keep audio and video locked (wait on buffer)** is how it starts. The film and the song wait for each other,
  for eight seconds at most. Then the show goes on without the one that failed, and the status line says so.
- **Never pause audio (live DJ)** keeps the music playing whatever happens. A late film catches up.

The status line says *Syncing audio & video...* for a moment after a GO, while the films get ready, and
*Waiting for audio...* when a song is late.

## If it goes wrong

- **When a song cannot be listened to**, the card names it and says why. Put the file back, then press
  **Try to listen once more**. Until then the song still plays if it can.
- **There is no sound.** See [No sound](../reference/troubleshooting.md#no-sound).
- **The song has no clear beat.** The card says *No clear beat: scenes change by loudness*, and the show changes where the music swells or falls.
- **A surface moved after making the show.** The **Beat & energy** card (or **Show maker** without songs) marks it *Out of date* and says *The show was made before you moved `<surface>`. Make it again to follow it.* with **Make it again**.
