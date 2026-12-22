---
updated: 2026-12-22
related: [music.md, self-running-list.md, ../design/looks.md]
---
# The show maker

Let lumap build a whole show from your surfaces and your songs.

**Make the show** on the Show maker card builds a whole show from what is mapped. Every surface
but those best kept dark gets a stack of looks, a scanned projector gets effects that follow its
real room (the room's edges traced in light, snow that settles on them, marbles that roll down them), and a cue list
that runs itself brings them in and out, ending in the dark.

A surface the scan found out of the projector's focus (a box close to the lens, say) gets
broad looks only: chases, outlines, wireframes, windows and stars blur away there, so the show
maker puts aurora on it instead. The surface's inspector and Design's **Library** say so
in red ("box is out of focus: no text or thin lines"), and also name a surface the scan read
badly over (clipped, washed out by daylight, or soft); hover for the whole story.

Every surface has a **part**, and its inspector says which: *Part in a made show: Star*.

| Part | What gets it | What a made show does with it |
|---|---|---|
| Stage | The wall, or a big surface with none like it | Carries the big looks |
| Star | A door, or else the biggest thing with a name of its own (*guitar*, *logo*) | Gets no looks of its own until the first big part, then comes in; with no big part, or alone on its projector, it is lit from the start |
| Chorus | Two or more of like size and shape | Smaller looks |
| Line | Something long and thin: a shelf, an edge | Smaller looks |
| Reading place | Something wide, and high enough for words | Smaller looks |
| Spark | Any other small thing | Smaller looks |
| Keep dark | A hidden surface, or one called *cables*, *switch*, *socket* or *mirror* | No looks of its own |

A door that is the biggest thing gets the hits of light as softly as a wall does.

A look on a wall behind a surface kept dark, and the effects that follow a scanned room, still cross it.

lumap guesses the part from the surface's name, what you typed in **Also called**, its size and
its shape. It knows English words only, and the sizes it goes by are first guesses. The last word of
a name counts: a *light switch* is kept dark, a *cable car* is not. A name with *mirror*, *cot*, *crib* or
*exit* as a word anywhere in it (but not *panel by the mirror*) is kept dark, as light there can dazzle somebody or hide the way out. This is a
guess from a name, not a safety check: look at what the light falls on before people come in. A *clock* or a
*radiator* is lit like any small thing and is never the Star. If every surface is one lumap keeps
dark, it makes no show and names them. You cannot choose a part yet. To change a
part, change the name: call a box *the door* and it is the Star. A show you made before keeps what it has until
you make it again.

With songs in the Music card the show is a choreography. lumap listens to each song for its
**tempo** (how fast it is, in beats per minute or **BPM**), its beats, its **bars** (groups of
beats: four in most songs, three in a waltz) and how loud each stretch is. It follows a song that
speeds up or slows down, and fast drum music is not halved. It listens to the first two hours of
a song, so a very long mix takes no more of the computer's memory than that; past two hours the
song plays on without beats found.

lumap also finds the **parts** of a song: where it starts quietly, where it rises, its big part,
where the drums stop, and that the big part comes back. The wall changes when the song does, and
only then: every part opens with a scene of its own on the first beat of a bar, and a part that
comes back brings its scene back. Quiet parts get slow fades and calm looks (stars, aurora, rain,
candlelight), the big part gets a fast cut, a busy look and a hit of light on every bar, and a
rise gathers hits before it. In a part of over a minute another look comes in slowly, so the wall
is not one picture for a whole song; a song that never changes is one such part, with no hits. In a
night of loud songs a gentle one stays gentle, its big part too.

Looks with a pulse (the disco floor, the edge chase) keep the song's own beat: the floor changes on
the kick, after a GO, a scrub and a pause too. Any look with a pulse does when *Keep the song's
beat* is ticked in its settings.

A song with no clear beat (a drone, a slow piano piece, a speech) is not given one: the Beat &
energy card says *No clear beat: scenes change by loudness*, and the show changes scene as the
music swells and falls, with no hits.

A show made with an older lumap plays as it did. Its songs were heard before lumap knew parts:
press *Listen again* to give it scenes that follow them.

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

lumap listens to a song as soon as you add it, and what it heard is kept in the project, so making
the show (or making it again after reopening the file) seldom has to wait. The **Beat & energy** card
draws it as [the song strip](music.md#the-song-strip): the song's parts as named blocks, and under them
one column a bar, as tall as the bar is loud; click or drag it to hear the music from there
(on the [Storyboard](cues.md#the-storyboard) it puts the whole show there, cues and all).
For the song selected in the Music card (or the one playing) it shows the tempo: **x0.5** and
**x2** fix a tempo heard twice too fast or too slow, and **Tap BPM** takes it from four or more
taps along with the beat. The beats lumap heard are kept too, so these keep the bars on them:
a tap a little off does not drift away over a long song, and in a song that slows down the bars
slow down with it. The 3/4 and 4/4 switches count the bars in three or four, and **This is one**,
pressed on the first beat of a bar while the song plays, puts the bars there. The show changes at
the parts, so a part whose edge you move on the strip moves the change with it. *Keep my surface content* makes the show put its looks on top of
what your own surfaces show instead of turning them off. When the music, a tempo or that
choice has changed since the show was made, the card says *Out of date*: **Rebuild show**
makes it again from what is kept, *Listen again* listens afresh. A part you moved stays where you put it either way, and the status
bar says how many did.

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
