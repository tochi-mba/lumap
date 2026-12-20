---
updated: 2026-12-20
related: [music.md, self-running-list.md, ../design/looks.md]
---
# The show maker

Let lumap build a whole show from your surfaces and your songs.

**Make the show** on the Show maker card builds a whole show from what is mapped. Every surface
gets a stack of looks, a scanned projector gets effects that follow its real room (the room's
edges traced in light, snow that settles on them, marbles that roll down them), and a cue list
that runs itself brings them in and out, ending in the dark.

A surface the scan found out of the projector's focus (a box close to the lens, say) gets
broad looks only: chases, outlines, wireframes, windows and stars blur away there, so the show
maker puts aurora on it instead. The surface's inspector and Design's **Library** say so
in red ("box is out of focus: no text or thin lines"), and also name a surface the scan read
badly over (clipped, washed out by daylight, or soft); hover for the whole story.

With songs in the Music card the show is a choreography. lumap listens to each song for its
**tempo** (how fast it is, in beats per minute or **BPM**), its **bars** (groups of beats, four in
most songs) and how loud each stretch is. Scenes change on the first beat of a phrase;
quiet passages get slow fades and calm looks (stars, aurora, rain, candlelight), loud ones get
fast cuts, busy looks and a hit of light on every bar; looks with a pulse (the disco floor, the
edge chase) keep the song's own beat: the floor changes on the kick, after a GO, a scrub and a
pause too. Any look with a pulse does when *Keep the song's beat* is ticked in its settings.
*As long as the music* ends the show with the last song;
untick it for a length in minutes and the music fades out there. Without songs the show has the
same shape: it starts quietly, builds in waves and comes down again.

Everything the show maker adds is named `show-...`. Making the show again replaces the last one
and leaves the surfaces, content and cues you made yourself alone (your cues stay after the
made ones), and it is one undo step. *Remove made show* takes it out again. The hits are
folded under their scene in the running order: the **+** on a scene lists its own, and *List
hits too* lists them all. Folded or not, they run. The made layers and looks are driven by
the made cues, so Design's layers and library, the command palette and the phone remote's
faders leave them out; tick *Show made show layers* above Design's layers to list them.

Making a show never stops the one that is on. When the new show is ready while cues run, or while
the editor is locked live, it waits, and so do songs you added: the card says "The new show is
ready. It waits until you unlock and this show is over." It goes in by itself then, or when you
press **Stop all**. **Rebuild cues on this track**, when you right-click a song, does not wait: the
show plays on from the same moment.

What lumap heard in each song is kept in the project, so making the show again (or after
reopening the file) needs no listening. The **Beat & energy** card draws it along the music:
one column a bar, as tall as the bar is loud; click or drag it to hear the music from there
(on the [Storyboard](cues.md#the-storyboard) it puts the whole show there, cues and all).
For the song selected in the Music card (or the one playing) it shows the tempo: **x0.5** and
**x2** fix a tempo heard twice too fast or too slow, and **Tap BPM** takes it from four or more
taps along with the beat. *Keep my surface content* makes the show put its looks on top of
what your own surfaces show instead of turning them off. When the music, a tempo or that
choice has changed since the show was made, the card says *Out of date*: **Rebuild show**
makes it again from what is kept, *Listen again* listens afresh.

## The scenes it picks from

Each part of the music gets a scene, named in the running order. The show opens with *First light*, a
soft line of light round the edges of your room.

| How loud the music is | Scenes |
|---|---|
| Quiet | *Night sky*, *Northern lights*, *Rain on glass*, *Snowfall*, *Candlelight*, *Solar nebula* |
| In between | *Night windows*, *Deep water*, *Breathing bricks*, *Marble run*, *Wire cube*, *Tetris*, *Contour map*, *Bauhaus*, *Laser lines* |
| Loud | *Disco floor*, *Kaleidoscope*, *Plasma storm*, *Wildfire*, *Everything at once* |

The names say what you see: *Deep water* is rain with slow waves of light, *Contour map* the lines of a hiking map,
*Laser lines* thin beams, *Plasma storm* and *Wildfire* fast colour and flames, and *Everything at once*
the peak of the show.
