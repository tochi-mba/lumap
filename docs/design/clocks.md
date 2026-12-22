---
updated: 2026-12-15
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

Settings: *Clock face*, *Show seconds*, *24 hours*, *Wide digits* (each greyed out where the table
says no), *Clock glow* and *Clock colour*. Addresses: `/source/<id>/face` (a name such as
`split_flip`, the menu label, or the place in the menu from 0), `seconds`, `hours24`, `wide`,
`glow` (0 to 1) and `color/r`, `color/g`, `color/b`, `color/a`. *Sun horizon* uses the place set
under the Ambient scene's day parts. More on each face is below.

## More on each face

- **The clock.** Its settings are in the content inspector: hands or digits, seconds, 12 or
  24 hours, its colour, a *Clock glow* (a soft halo round the strokes, like a lit sign) and
  *Wide digits*, which draws the digits wide while no surface shows the clock (the Digits, Pulse,
  Split flap and Bauhaus faces).
- **The shape.** On a surface a clock always takes that surface's shape and is never stretched. A
  dial stays round in the middle, digits stand in a row on a wall or a shelf and one above
  another on a door, the word clock is one line on a strip, and the sun horizon runs along it with
  the time beside it. One clock on several surfaces is drawn for the largest.
- **In a bright room** every face drops its faint
  marks (minor ticks and dots, the seconds digits) and thickens the rest. Put a clock where the
  projector is in focus and the surface is dark: that is where it can be read.
- **Two modern faces.** *Orbit* is a dial of hour dots and two hands, with the minute counting
  down round the rim as a ring of dots that a bright one eats, one a second; the whole ring
  comes back when the minute turns. *Pulse* is hours and minutes in large digits with a colon
  that ticks and tocks (both dots swell every ten seconds) and a row of twelve dots under it
  that goes out five seconds at a time. Neither shows seconds as numbers, so they read from
  across the room.
- **Four art faces.** *Words* is a word clock: eleven letters by ten with the words of the time
  lit (IT IS TEN PAST NINE) to the five minutes, the other letters faint, and a dot in a corner
  for each minute past; it reads to the minute, so it has no seconds. *Split flap* puts the
  hours and minutes (and the seconds, on a third tile) on big dim tiles with a hinge across
  each, and a tile flips over in under a fifth of a second when its number changes. *Sun
  horizon* lays the day along a horizon: today's arc of daylight from sunrise to sunset (worked
  out offline for the place under *Day parts*, or guessed from the time zone), taller and wider
  in summer, the sun riding it by day and the moon a ring on the faint dip below by night, with
  sunrise, sunset and the time written. *Bauhaus* is a Swiss poster: an oversized hour, a
  hairline cross through a dial, a quarter-circle wedge that turns with the hour, a bar for the
  minute and a thin sweep for the seconds. In a bright room the word clock's faint letters, the night dip and the
  twilight ticks, the tiles' dim card (only its edge stays) and the seconds sweep are left out.
  Every clock setting is live: `/source/<id>/face` (a name such as `split_flip`, or the place in
  the menu from 0), `seconds`, `hours24`, `wide`, `glow` and `color/r|g|b|a`, from OSC, MIDI or a
  cue. A clock held still with `LUMAP_CLOCK_TIME` also holds its date at the March equinox.
