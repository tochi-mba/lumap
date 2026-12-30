---
updated: 2026-12-22
related: [music.md, self-running-list.md, ../design/looks.md]
---
# The show maker

Let lumap build a whole show from your surfaces and your songs.

## Before you start

- At least one [surface](../design/surfaces.md). A [scanned](../rig/scan.md) room gives more: effects that follow
  its real edges.
- [Songs](music.md#add-songs), if the show is to follow music. It works without them too.

## Make a show

1. Open **Perform**, then the **Show** tab on the right.
2. On the **Show maker** card, leave **As long as the music** ticked. Or untick it and set **Show length**
   in minutes. For music longer than 60 minutes, the box says **The first 60 minutes (the music is 90:00)** for a 90-minute track.
3. Press **Make the show**.
4. Press **GO**.

You should see new cues in the list, and the show running by itself from the first one to a dark wall at the
end.

**Make the show again** replaces the last made show. Your own surfaces, content and cues stay.
**Remove made show** takes it out. Each is one undo step.

## Keep your own pictures in it

Turn on **Keep my surface content** on the **Show maker** card (always visible, with or without songs).
The made looks then go on top of what your surfaces show, instead of turning them off. When it is off,
your own surfaces fade out while the made show plays and return to their previous brightness when it
stops or when you press **Remove made show**.

## Make it again after a change

When the music, a tempo, that switch, or a surface's corners has changed, the card says *Out of date*.

- If you moved a surface after the show was made, it says *The show was made before you moved
  `<surface>`. Make it again to follow it.* with **Make it again**.
- **Rebuild show** makes it again from what lumap heard before.
- **Listen again** listens to every song afresh, then makes it. Use this for a show from an older lumap, whose
  songs have no parts yet.

Parts you moved on [the song strip](music.md#the-song-strip) stay where you put them.

Making a show never stops the one that is on. The new one waits, and the card says so. It goes in when the show is
over, or when you press **Stop all**.

## Change one part of it

- On the [Storyboard](cues.md#the-storyboard), **Remix** tries another look on one moment.
- Move the edge of a part on [the song strip](music.md#the-song-strip), then press **Rebuild show**. The change on
  the wall moves with it.
- The hits are folded under their scene in the **Cue list**. The **+** on a scene shows its own, and
  **List hits too** shows them all.

## The part each surface plays

Every surface has a **part**, and its inspector says which: *Part in a made show: Star*.

| Part | What gets it | What a made show does with it |
|---|---|---|
| Stage | The wall, or a big surface with none like it | Carries the big looks |
| Star | A door, or else the biggest thing with a name of its own (*guitar*, *logo*) | Gets no looks of its own until the first big part, then comes in. With no big part, or alone on its projector, it is lit from the start |
| Chorus | Two or more of like size and shape | Smaller looks |
| Line | Something long and thin: a shelf, an edge | Smaller looks |
| Reading place | Something wide, and high enough for words | Smaller looks |
| Spark | Any other small thing | Smaller looks |
| Keep dark | A hidden surface, or one called *cables*, *switch*, *socket* or *mirror* | No looks of its own |

- A door that is the biggest thing gets the hits of light as softly as a wall does.
- A look on a wall behind a surface kept dark still crosses it. So do the effects that follow a scanned room.
- lumap guesses the part from the surface's name, what you typed in **Also called**, its size and its shape. It
  knows English words only, and the sizes it goes by are first guesses.
- The last word of a name counts: a *light switch* is kept dark, a *cable car* is not.
- A name with *mirror*, *cot*, *crib* or *exit* as a word anywhere in it (but not *panel by the mirror*) is kept
  dark, as light there can dazzle somebody or hide the way out.
- This is a guess from a name, not a safety check. Look at what the light falls on before people come in.
- A *clock* or a *radiator* is lit like any small thing and is never the Star.
- If every surface is one lumap keeps dark, it makes no show and names them.
- You cannot choose a part yet. To change a part, change the name: call a box *the door* and it is the Star.
- A show you made before keeps what it has until you make it again.

## How the show maker chooses

lumap listens to each song for three things:

- **The tempo:** how fast it is, in beats per minute, or **BPM**. A calm song has about 70, a dance song
  about 120.
- **The bars:** a **bar** is a group of beats, the "one, two, three, four" you count along with. Most songs have
  four beats in a bar, a waltz has three.
- **The parts:** where the song starts quietly, where it rises, its big part, where the drums stop, and where the
  big part comes back.

The wall changes when the song does. Each part opens with a scene of its own, on the first beat of a bar. A part
that comes back brings its scene back.

- Quiet parts get slow fades and calm looks.
- The big part gets a fast cut, a busy look and **hits**: short flashes of light on the beat.
- A rise gathers hits before it.
- In a part of over a minute, another look comes in slowly.

A song with no clear beat gets no hits. The show then changes scene where the music swells and falls. Without
songs the show has the same shape: it starts quietly, builds in waves and comes down again.

A surface that the scan found out of the projector's focus gets aurora in place of a look with thin lines or stars.
Those would blur away there.

## The scenes it picks from

The show opens with *First light*, a soft line of light round the edges.

| How loud the music is | Scenes |
|---|---|
| Quiet | *Night sky*, *Northern lights*, *Rain on glass*, *Snowfall*, *Candlelight*, *Solar nebula* |
| In between | *Night windows*, *Deep water*, *Breathing bricks*, *Marble run*, *Wire cube*, *Tetris*, *Contour map*, *Bauhaus*, *Laser lines* |
| Loud | *Disco floor*, *Kaleidoscope*, *Plasma storm*, *Wildfire*, *Everything at once* |

## If it goes wrong

- **Make the show** is grey: point at it. There is no surface yet, or the show is live.
- The changes come at the wrong moment: see [Fix the tempo](music.md#fix-the-tempo).
