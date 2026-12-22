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
   in minutes.
3. Press **Make the show**.
4. Press **GO**.

You should see new cues in the list, and the show running by itself from the first one to a dark wall at the
end.

**Make the show again** replaces the last made show. Your own surfaces, content and cues stay.
**Remove made show** takes it out. Each is one undo step.

## Keep your own pictures in it

Turn on **Keep my surface content** on the **Beat & energy** card. The made looks then go on top of what your
surfaces show, instead of turning them off.

## Make it again after a change

When the music, a tempo or that switch has changed, the card says *Out of date*.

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
