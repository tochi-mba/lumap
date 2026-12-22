---
updated: 2026-12-22
related: [room-effects.md, library.md, ../ambient/atmospheres.md]
---
# Looks

Ready-made moving pictures you put on a surface with one click.

59 looks: ready-made generators, each with a colour, speed and blend mode. They are grouped by
category, in this order: *Scenes* (21), *Illusions* (7 optical illusions that hold from anywhere
in the room), *Edges* (4), *Facade* (10), *Nature* (7), *Party* (3), *Romance* (2), *Seasonal* (3)
and *Classic* (2).

- In the **Library**, the *Looks* filter shows every category; the *All* view opens on
  the best twelve, a few of every sort, and *Show every look* unfolds the rest. Each tile has a
  small moving preview; hover for where it works best. Search finds a look by name,
  description, category or [what it is for](#find-a-look-for-an-occasion).
- **On the welcome screen**, *Try a look* puts one on every surface.
- **In the Ambient workspace**, *Ambient content* lists each as *Look: \<name>*.
- **From the command line**, `lumap looks` prints every look with its category and one line on
  where it works; `lumap new FILE --look NAME` writes the demo with that look on every surface.

A look becomes a generator source in the show, so its tint and speed change in the inspector like
any source. *+ Add* > *Generator* adds a new one of its own by category, under the same names and
with the look's own colour and speed: 63 patterns in 9 groups.

## Use a look

**Looks** are ready-made generators with a colour, speed and blend mode: *Try a look* on the
welcome screen puts one on every surface; a tile in Design's *Library* (filter *Looks*) puts one
on the selected surfaces (one undo step either way); `lumap new FILE --look NAME` writes the demo with it;
`lumap looks` lists them. Change the generator's tint or speed afterwards like any source.

**What you set is kept.** The first time you choose a look it comes with its own colour, speed and
answer to the music. After that it is yours: choose it again, or put it on a second surface, and
it keeps what you set. Every surface that shows the look shows the same one, so a new tint
changes on all of them. For a second copy with its own settings, press *Make unique*.

**Reset this look**, in the look's settings, gives it its own colour, speed and answer to the
music back. It is grey while there is nothing to reset, and one undo brings your settings back.
A cue still puts back the values it was stored with.

## Find a look for an occasion

Type what the evening is for in the Library's search: *party*, *birthday*, *wedding*, *calm*,
*sleep*, *kids*, *christmas*, *halloween*, *snow*, *winter*, *space*, *ocean* and more. It finds
only looks and room effects that really suit the word. When nothing does, lumap says so and
offers words that work; press one to search for it. The assistant understands the same words.

## Looks and music

These looks move with the music from the start, and keep the song's beat where they have one:
*Edge chase*, *Neon outline*, *Scanner*, *Tetris*, *Wire cube*, *Bauhaus grid*, *CRT phosphor*,
*Kaleido*, *Disco floor*, *Laser lissajous*, *Plasma* and *Somebody's in there*. With no music
playing they run at their own speed. Untick *Move with the music* to hold one still to it. A show
saved before this keeps what it had.

## No look flashes too fast

More than three flashes a second can trigger seizures in people with photosensitive epilepsy. So
lumap never draws a look faster than that, whatever its speed is set to and wherever the speed
comes from: the slider, a cue, a controller or another app. When the speed asks for more, a line
under it says how fast the look would flash and the speed it is held at:

| Pattern | Held at speed |
|---|---|
| Strobe | 1.2 |
| Disco floor | 1.5 |
| Barber pole | 2.7 |
| Campfire | 3 |
| Infinite shaft | 3.7 |
| Waterfall drift | 4.9 |
| Scanner | 5 |
| Wire cube | 5 |

Every other pattern is held only at a speed of 7.5 or more, past the end of the slider. This
covers each look by itself.

The whole picture is held as well, on every projector, whatever makes it: a film, a game, or several
looks laid over each other. When a quarter of what is lit would flash more than three times a second,
lumap turns the picture down until it no longer does, and the status line says *Softened: too fast a
flash.* The brightness fades back about a second after the fast flashing ends. No show, cue,
controller or other app can lift this. The limit does not cover a flash on a small part of the
picture (less than about a tenth), or what lumap draws while it scans the room.

A wall that is white nearly all over is shown at about 80 % brightness. For a big or bright room,
untick **Soften large areas of white** in **Settings**.

## Scenes and illusions

**Built-in scenes and optical illusions.** Design's **Library** includes *Scenes*
(*Astrolabe vault*, *Kyoto rain window*, *Cathedral corridor*, *Kintsugi moon*, *Cove molding*,
*Water caustics*, *Cartographer compass*, *Abyssal hallway*, *Orbital airlock*,
*Escher stairwell*, *Bioluminescent jelly*, *Monolith rift*, *Floating Saturn*,
*Nocturnal alley*, *Tesseract prism*, *Clockmaker workshop*, *Neon subway portal*,
*Paper-cut forest*, *Ukiyo-e torii storm*, *Cathedral stained glass*, *Lantern attic village*) and *Illusions* (*Cafe wall*, *Barber pole*,
*Infinite shaft*, *Spinning column*, *Stepping feet*, *Lilac chaser*, *Waterfall drift*),
bringing fifty-nine ready-to-use looks out of the box alongside click-or-drag *Widgets*.

## Edges, walls, nature and the rest

| Look | What it shows | Good on |
|---|---|---|
| Edge chase | A light that runs round the edge | A box, a door, a screen |
| Neon outline | A neon border that breathes | One surface for each object |
| Scanner | A bar of light that sweeps across, then down | The front of a building |
| Somebody's in there | Light leaking out all round a closed door, feet going past under it, and a party with music; it adds a surface behind the door ([Light round a closed door](somebodys-in-there.md)) | A door, a cupboard |
| Breathing bricks | A brick wall that moves in waves | A brick wall, with the courses lined up |
| Night windows | Windows that light up and go dark | A building at night |
| Tetris | Blocks that fall and stack up; *Start again* runs it from its first blocks | A wall |
| Wire cube | A turning cube of lines | A flat, square surface |
| Topo contours | The height lines of a map, slowly moving | A wall, a floor |
| Bauhaus grid | Coloured circles and quarter discs that turn in a grid | Tiles, panels |
| Sun shafts | Warm light from above with dust in it, leaning the way the real sun does at that hour | A tall wall, a stairwell |
| Window light | Sun through a window that is not there, leaf shadows stirring in it, slanted and coloured for the hour; street light and a passing car at night | A plain wall with no window |
| CRT phosphor | An old green screen with lines | A box, a frame |
| Kinetic moire | Two sets of fine rings that slide past each other | A flat surface in sharp focus |
| Rain on glass | Faint blue rings that spread on the dark, like rain on still water | A wall, a floor |
| Campfire | Flames that rise | A wall, a column |
| Northern lights | Slow curtains of light | A ceiling, a dome |
| Starfield | Stars that twinkle and drift; *How many stars* fills or empties the sky | Any dark surface |
| Hearth embers | Glowing coals and sparks | A fireplace, a low wall |
| Solar nebula | A cloud of gas round a bright star | A ceiling, a round surface |
| Ink flow | Glowing ink that sinks through black water | A wall |
| Disco floor | Coloured tiles that change twice a second, or on the beat of the song | A floor |
| Kaleido | A turning kaleidoscope | A round surface, centred on it |
| Laser lissajous | Laser ribbons over a fan of rays | A party wall, with the music |
| Anniversary | Soft hearts that drift up | A first dance |
| Candlelight | One candle flame in a soft glow | A dinner table, an alcove |
| Cherry blossoms | Petals that fall | A garden party |
| Sky lanterns | Lanterns that rise | An autumn evening |
| Frost crystal | A crystal that grows and melts | A window, a round surface |
| Plasma | Waves of colour that flow | Any surface |
| Radar | A green sweep on black | A round surface |
