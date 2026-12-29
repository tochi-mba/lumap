---
updated: 2026-12-22
related: [room-effects.md, library.md, ../ambient/atmospheres.md]
---
# Looks

Ready-made moving pictures you put on a surface with one click.

Looks are ready-made generators, each with a colour, speed and blend mode. They are grouped by
category, in this order: *Scenes*, *Illusions* (optical illusions that hold from anywhere in the
room), *Edges*, *Facade*, *Nature*, *Party*, *Romance*, *Seasonal* and *Classic*. `lumap looks`
lists every one.

## Put a look on a surface

**Before you start:** a [surface](surfaces.md) that fits the wall.

1. In Design, select the surface.
2. Open the **Library** and press *Looks* above the tiles. In the *All* view the library opens on
   the best twelve, a few of every sort, and *Show every look* unfolds the rest.
3. Hold the pointer over a tile to read where the look works best.
4. Click the tile. A tile that is already on the selected surface shows *On - click to take off* when you hover over it. You can also drag a tile onto empty space on the canvas (*Drop to make a surface here*) to create a surface and place the look in one undo step.

**You should see:** the look on the surface, on the canvas and on the wall. One undo takes it off again.

**If it goes wrong:**

- The wall shows nothing: see [Nothing on the wall](../reference/troubleshooting.md#nothing-on-the-wall).
- lumap says the look cannot go there: *Somebody's in there* needs a projector that reaches the wall
  round the door. See [Light round a closed door](somebodys-in-there.md).
- The search finds nothing: try another word. It finds a look by name, by category or by
  [what it is for](#find-a-look-for-an-occasion).

There are more ways in:

- **On the welcome screen**, *Try a look* puts one on every surface.
- **In the Ambient workspace**, *Ambient content* lists each as *Look: \<name>*.
- **From the command line**, `lumap looks` prints every look with its category and one line on
  where it works; `lumap new FILE --look NAME` writes the demo with that look on every surface.

## Make it yours

A look becomes a generator source in the show, so its tint and speed change in the inspector like
any source. *+ Add* > *Generator* adds a new one of its own by category, under the same names and
with the look's own colour and speed: 76 patterns in 9 groups.

These settings are in the inspector's *Content* tab:

| Setting | What it does |
|---|---|
| *Animation speed* | How fast it moves. 0 holds it still. |
| *Tint* | Its colour |
| *Move with the music* | The look follows the songs and sounds that play: see [Looks and music](#looks-and-music) |
| *Keep the song's beat* | A look with a pulse keeps time with the song |
| *Reset this look* | Gives it its own colour, speed and answer to the music back. Grey while there is nothing to reset. |

**What you set is kept.** The first time you choose a look it comes with its own colour, speed and
answer to the music. After that it is yours: choose it again, or put it on a second surface, and
it keeps what you set. Every surface that shows the look shows the same one, so a new tint
changes on all of them. For a second copy with its own settings, press *Make unique*.

A cue still puts back the values it was stored with.

## Find a look for an occasion

Type what the evening is for in the Library's search: *party*, *birthday*, *wedding*, *calm*,
*sleep*, *kids*, *christmas*, *halloween*, *snow*, *winter*, *space*, *ocean* and more. It finds
only looks and room effects that really suit the word. When nothing does, lumap says so and
offers words that work; press one to search for it. The assistant understands the same words.

## Looks and music

These looks move with the music from the start, and keep the song's beat where they have one:
*Edge chase*, *Neon outline*, *Scanner*, *Tetris*, *Wire cube*, *Bauhaus grid*, *CRT phosphor*,
*Kaleido*, *Disco floor*, *Laser lissajous*, *Flame organ*, *Plasma* and *Somebody's in there*. With no music
playing they run at their own speed. Untick *Move with the music* and the look takes no notice of it. A
show saved before this keeps what it had.

Every other look can move with the music too. Most dim a little between beats and come back to full on
each one. A look answers at most three beats a second, and nothing changes while nothing plays. The
address is `/source/<id>/audio_reactive`.

## No look flashes too fast

**Warning:** more than 3 flashes a second can trigger seizures in people with photosensitive epilepsy.
lumap holds each look below that by itself. A film, a shared window, the picture of another program, or
several looks laid over each other, can still flash faster. Look at the whole wall before you let people
in.

lumap never draws one look faster than that, whatever its speed is set to and wherever the speed comes
from: the slider, a cue, a controller or another app. When the speed asks for more, a line under it says
how fast the look would flash and the speed it is held at. `lumap validate` says it too. *Strobe*
flashes 2.5 times a second at speed 1.

| Pattern | Held at speed |
|---|---|
| Strobe | 1.2 |
| Disco floor | 1.5 |
| Barber pole | 2.7 |
| Campfire, Christmas fireside | 3 |
| Infinite shaft | 3.7 |
| Waterfall drift | 4.9 |
| Scanner | 5 |
| Wire cube | 5 |

Every other pattern is held only at a speed of 7.5 or more, past the end of the slider.

A look that moves with the music answers at most three beats a second. In a faster song it takes every other beat.
Its light follows the eased bass rather than sudden loudness spikes, so short loud hits with little between them
do not flash it faster.

## What the wall gets

What a look does not light is true black, so the projector throws nothing there. A look is drawn at the
shape of the surface that shows it. A scene painted from a tall photograph keeps the photograph's shape
so nothing is stretched: when the surface is within 1.35 of the scene's shape it crops evenly, and on a
wider or taller surface it shows the picture whole with soft, dimmed mirrored sides fading to black at
the border. Atmospheric looks share a quarter-size bright-pass glow pass that adds light only near bright
parts and leaves pure black areas dark. On the processor, looks stay at their 256-pixel base size until
release timing shows a larger size fits inside an 8 ms frame; higher-resolution rendering belongs on the
graphics card.

## Looks for Christmas

The Christmas collection has three scenes. Each takes the shape of the surface you
put it on, ends in black at its edge so that the light shows no box, and moves with the music. In
silence it stays alive and calm enough for a whole evening.

| Look | What it shows | Its own setting |
|---|---|---|
| Winter window | The surface is a window with a snowy wood and a lit cottage behind it. Frost creeps in from the corners of its panes, snow settles on its bars and its sill, and candles inside warm the snow near them | *How much snow, in %* |
| Christmas tree | A fir with a star, baubles and gifts, whose lights light its needles and chase each other in four patterns. A door gets one, a wide wall three, a shelf a row | *How coloured the lights are, in %*: `0` is warm white |
| Christmas fireside | Logs burning in a stone hearth under a garland, their light moving on the stones. A tall surface has candles and a wreath over the mantel | *How big the fire is, in %* |

Each does one thing worth waiting for: a sleigh crosses the moon, the lights run up the tree and
its star bursts, the logs settle in a rush of sparks. It comes by itself every two to three
minutes. To have it now, press **Big moment now** in the look's settings, or press `E`. The phone,
a controller, a rule and a cue can ask too, as for [a room effect](room-effects.md#big-moment-now).
A look takes about 8 seconds for it and starts no second one before it is over.

**To place one.** On a real door or window, drag the surface's corners to its edges, so that the
drawn sill lies on the real one. The Winter window's sill and the fireside's hearth stone are at the
bottom of the picture.

## Scenes and illusions

**Built-in scenes and optical illusions.** Design's **Library** includes *Scenes*
(*Astrolabe vault*, *Kyoto rain window*, *Cathedral corridor*, *Kintsugi moon*, *Cove molding*,
*Water caustics*, *Cartographer compass*, *Abyssal hallway*, *Orbital airlock*,
*Escher stairwell*, *Bioluminescent jelly*, *Monolith rift*, *Floating Saturn*,
*Nocturnal alley*, *Tesseract prism*, *Clockmaker workshop*, *Neon subway portal*,
*Paper-cut forest*, *Ukiyo-e torii storm*, *Cathedral stained glass*,
*Lantern attic village*) and *Illusions* (*Cafe wall*, *Barber pole*,
*Infinite shaft*, *Spinning column*, *Stepping feet*, *Lilac chaser*, *Waterfall drift*),
bringing dozens of ready-to-use looks out of the box alongside click-or-drag *Widgets*.
Each Odyssey scene crops inside its artwork bounds (no double black border), adds gentle
depth-weighted parallax (up to 1.5%), animates a living subject, and stages one calm recurring
event every 20 to 40 seconds.

Some scenes are tall pictures, made for a door or a panel. lumap does not stretch them by itself. On
a surface close to its own shape, a tall scene fills the surface and loses a little at two edges. On
a wide wall you see all of it in the middle, with its own soft reflection on each side, fading to
black. If you press a choice under [Picture shape](surfaces.md#picture-shape), you get that instead:
*Fill* cuts the scene to cover the surface, *Whole picture* always shows all of it, and *Stretch*
pulls it to the surface's shape. Press *Automatic* to let the scene fit itself again.

## Edges, walls, nature and the rest

| Look | What it shows | Good on |
|---|---|---|
| Edge chase | A light that runs round the edge | A box, a door, a screen |
| Neon outline | A neon border that breathes | One surface for each object |
| Scanner | A bar of light that sweeps across, then down | The front of a building |
| Somebody's in there | Light leaking out all round a closed door, feet going past under it, and a party with music; it adds a surface behind the door ([Light round a closed door](somebodys-in-there.md)) | A door, a cupboard |
| Breathing bricks | A brick wall that moves in waves | A brick wall, with the courses lined up |
| Night windows | Windows that light up and go dark | A building at night |
| The sleeping door | A warm wood door with two closed eyes that breathes slowly and wakes up to music; *How lightly it sleeps* sets how easily bass opens its eyes | A door, a shelf back, a panel |
| Tetris | Blocks that fall and stack up; *Start again* runs it from its first blocks | A wall |
| Wire cube | A turning cube of lines | A flat, square surface |
| Topo contours | The height lines of a map, slowly moving | A wall, a floor |
| Bauhaus grid | Coloured circles and quarter discs that turn in a grid | Tiles, panels |
| Sun shafts | Warm light from above with dust in it, leaning the way the real sun does at that hour | A tall wall, a stairwell |
| Window light | Sun through a window that is not there, leaf shadows stirring in it, slanted and coloured for the hour; street light and a passing car at night | A plain wall with no window |
| CRT phosphor | An old green screen with lines | A box, a frame |
| Kinetic moire | Two sets of fine rings that slide past each other | A flat surface in sharp focus |
| Under the wallpaper | Dim sage-and-cream stripes with a shaded lump running beneath them | A door, a panel, a wardrobe side |
| Rain on glass | Raindrops that slide down the glass with wet trails over faint spreading rings | A wall, a floor |
| Campfire | Separate tongues of flame with rising sparks over glowing coals | A wall, a column |
| Northern lights | Shimmering vertical rays in a curtain that never clips | A ceiling, a dome |
| Starfield | Stars that twinkle and drift; *How many stars* fills or empties the sky | Any dark surface |
| Hearth embers | Glowing coals and sparks | A fireplace, a low wall |
| Solar nebula | A cloud of gas round a bright star | A ceiling, a round surface |
| Ink flow | Glowing ink that sinks through black water | A wall |
| Disco floor | Coloured tiles that change twice a second, or on the beat of the song | A floor |
| Kaleido | A turning kaleidoscope | A round surface, centred on it |
| Laser lissajous | Laser ribbons over a fan of rays | A party wall, with the music |
| Anniversary | Soft hearts that drift up | A first dance |
| Candlelight | One flickering candle flame with a dark wick and glowing wax below | A dinner table, an alcove |
| Cherry blossoms | Larger petals falling from a blossoming branch | A garden party |
| Sky lanterns | Lanterns that rise | An autumn evening |
| Frost crystal | A crystal that grows and melts | A window, a round surface |
| Winter window | A window onto a moonlit, snowy wood ([Looks for Christmas](#looks-for-christmas)) | A door, a window, a shelf |
| Christmas tree | A dressed fir whose lights chase each other | A door, a wall, a shelf |
| Christmas fireside | A log fire in a stone hearth | A wall, a chimney breast, a cupboard door |
| Plasma | Waves of colour that flow | Any surface |
| Radar | A green sweep on black | A round surface |
