---
updated: 2026-12-22
related: [widgets.md, style-packs.md, ../ambient/pieces.md]
---
# Clocks

Eight clock faces, and which one reads best where.

8 clock faces. A clock shows the computer's local time.

| *Clock face* | What it looks like | Wide | 12/24 h | Seconds |
|---|---|---|---|---|
| *Hands* | Hands on a dial; reads at a glance on a round object | no | no | yes |
| *Digits* | Seven-stroke digits | yes | yes | yes |
| *Orbit* | Hour dots and two hands; the minute counts down round the rim as a ring of dots | no | no | yes |
| *Pulse* | Large digits with a ticking colon; the minute counts down as a row of dots underneath | yes | yes | yes |
| *Words* | A word clock: eleven letters by ten, the time lit in words to the five minutes, a corner dot per minute past | no | no | no |
| *Split flap* | Hours and minutes on big dim tiles with a hinge; a tile flips when its number changes | yes | yes | yes |
| *Sun horizon* | Today's arc of daylight, the sun (or the moon) on it where it is now, the time under | no | yes | yes |
| *Bauhaus* | An oversized hour, a hairline cross, a wedge that turns with the hour, a bar for the minute, a sweep for the seconds | yes | yes | yes |

## Put a clock on a surface

**Before you start:** a [surface](surfaces.md) that is in focus, flat and dark. That is where a clock can
be read: see [Put text where it can be read](focus-map.md#put-text-where-it-can-be-read).

1. Select the surface in Design.
2. In the **Library**, press *Widgets* above the tiles and click the clock you like. Each face
   has a tile.
3. Change the *Clock face* and the rest in the inspector.

**You should see:** the time on the surface.

**If it goes wrong:**

- It is hard to read: choose *Digits* or *Pulse*, and look at *Where this text reads well*.
- The time is wrong: lumap shows the computer's clock. Set it there.

## Settings

A setting is grey where the table says no.

| Setting | What it does | Address |
|---|---|---|
| *Clock face* | Which face | `/source/<id>/face`: a name such as `split_flip`, or the place in the menu from 0 (`digital` still loads as a *Pulse* style) |
| *Show seconds* | Seconds, on the faces that have them | `/source/<id>/seconds` |
| *24 hours* | 24 hours or 12 | `/source/<id>/hours24` |
| *Wide digits* | Digits three times as wide as tall, to fill a shelf or the dark space under a counter | `/source/<id>/wide` |
| *Clock glow* | A soft halo round the strokes, like a lit sign | `/source/<id>/glow` (0 to 1) |
| *Clock colour* | The colour | `/source/<id>/color/r`, `color/g`, `color/b`, `color/a` |

OSC, MIDI and cues can change every one of them live.

## More on each face

- *Orbit*: a bright dot goes round the rim and eats one dot a second. The whole ring comes back when the
  minute turns.
- *Pulse*: the row under the digits has twelve dots and goes out five seconds at a time. Both dots of the
  colon swell every ten seconds.
- *Words*: the time stands in lit words, such as IT IS TEN PAST NINE, and the other letters are faint.
- *Split flap*: the seconds have a third tile.
- *Sun horizon*: today's arc of daylight is taller and wider in summer. Sunrise and sunset are written on
  it. They are worked out for the place set under *Day parts* in Ambient, or guessed from the time zone.
- *Bauhaus*: like a Swiss poster.

*Orbit* and *Pulse* have no seconds in figures, so they read from across the room.

On a surface a clock always takes that surface's shape and is never stretched. A dial stays round in
the middle, digits stand in a row on a wall or a shelf and one above another on a door, the word clock
is one line on a strip, and the sun horizon runs along it with the time beside it. *Wide digits* only
matters while no surface shows the clock. One clock on several surfaces is drawn for the largest.

*Digits* is kept as a saved style inside *Pulse*, so older shows that saved `face = "digital"` still
open and render the same way, and searching for `Digits` in the Library or Ctrl+K still finds it.

## Hour moments

Each clock face has its own calm visual moment at the top of the hour:

- *Hands*: a soft warm sweep moving around the dial.
- *Orbit*: a quiet wave rolling around the rim dots.
- *Pulse* (and legacy *Digits*): a soft pulse across the countdown dot row.
- *Words*: a warm glow drifting across the lit words.
- *Split flap*: a gentle left-to-right ripple across the tiles.
- *Sun horizon*: a slow shimmer across the daylight arc.
- *Bauhaus*: a soft angular swell around the quarter-circle wedge.

The hour moment is built for a bedroom wall: it lasts at most 6 seconds (4.5 seconds by default),
never flashes full white, changes brightness slowly (well under 3 times a second), stays silent
unless the room's sound for clocks is turned on, and returns the face byte-for-byte to its resting
look when it ends. It skips night hours unless *Also at night* is turned on, and never runs while a
show cue holds the clock.

In the core clock model, *Mark the hour* starts on by default, *Also at night* starts off, and
faces with a choice offer `"a sweep"` or `"a chime of light"`. Only the clock's lit pixels are
touched, so blank wall space stays dark and the clock's unstretched shape is kept on tall (`1:3`)
doors and wide (`3:1`) shelves.

In a bright room every face drops its faint marks and draws the rest thicker. *Hands*, *Digits* and
*Bauhaus* then drop their seconds too.

A clock held still with `LUMAP_CLOCK_TIME` also holds its date at the March equinox.
