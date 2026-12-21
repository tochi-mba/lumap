---
updated: 2026-12-21
related: [room-effects.md, library.md, ../ambient/atmospheres.md]
---
# Looks

Ready-made moving pictures you put on a surface with one click.

59 looks: ready-made generators, each with a colour, speed and blend mode. They are grouped by
category, in this order: *Scenes* (21), *Illusions* (7 optical illusions that hold from anywhere
in the room), *Edges* (4), *Facade* (10), *Nature* (7), *Party* (3), *Romance* (2), *Seasonal* (3)
and *Classic* (2).

- In the **Library**, the *Looks* filter shows every category; the *All* view shows the first
  and *Show every look* unfolds the rest. Each tile has a small moving preview; hover for where
  it works best. Search
  finds a look by name, description or category.
- **On the welcome screen**, *Try a look* puts one on every surface.
- **In the Ambient workspace**, *Ambient content* lists each as *Look: \<name>*.
- **From the command line**, `lumap looks` prints every look with its category and one line on
  where it works; `lumap new FILE --look NAME` writes the demo with that look on every surface.

A look becomes a generator source in the show, so its tint and speed change in the inspector like
any source. *+ Add* > *Generator* adds a plain generator by category instead:
63 patterns in 9 groups.

## Use a look

**Looks** are ready-made generators with a colour, speed and blend mode: *Try a look* on the
welcome screen puts one on every surface; a tile in Design's *Library* (filter *Looks*) puts one
on the selected surfaces (one undo step either way); `lumap new FILE --look NAME` writes the demo with it;
`lumap looks` lists them. Change the generator's tint or speed afterwards like any source.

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
| Rain on glass | Rings that spread where drops land | A window, a table |
| Campfire | Flames that rise | A wall, a column |
| Northern lights | Slow curtains of light | A ceiling, a dome |
| Starfield | Stars that twinkle and drift; *How many stars* fills or empties the sky | Any dark surface |
| Hearth embers | Glowing coals and sparks | A fireplace, a low wall |
| Solar nebula | A cloud of gas round a bright star | A ceiling, a round surface |
| Ink flow | Glowing ink that sinks through black water | A wall |
| Disco floor | Tiles that flash twice a second | A floor |
| Kaleido | A turning kaleidoscope | A round surface, centred on it |
| Laser lissajous | Laser ribbons over a fan of rays | A party wall, with the music |
| Anniversary | Soft hearts that drift up | A first dance |
| Candlelight | One candle flame in a soft glow | A dinner table, an alcove |
| Cherry blossoms | Petals that fall | A garden party |
| Sky lanterns | Lanterns that rise | An autumn evening |
| Frost crystal | A crystal that grows and melts | A window, a round surface |
| Plasma | Waves of colour that flow | Any surface |
| Radar | A green sweep on black | A round surface |
