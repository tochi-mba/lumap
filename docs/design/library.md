---
updated: 2026-12-22
related: [looks.md, widgets.md, media.md]
---
# The content library

Find something to show and put it on a surface.

A press puts a tile on; the next press of the same tile takes it off and brings back what was there.
The tile that is on has a bright edge. After any other change, a press puts it on again.

## Light and Set up

Solid light tiles and alignment patterns live in two clear sections, with a `one surface` or
`whole projector` tag on each tile:

- **Light:** light with no lamp in sight. **Lamplight** is a lamp close to the wall, **Table
  lamp** throws light up and down from a shade, **Candle glow** flickers from a candle just out of
  sight, **Picture light** falls from above, and **Soft wash** fills the whole surface evenly.
  Each is bright where the lamp would be, redder as it fades, and black before the surface's edge.
  Press a tile to put it on the selected surface and press it again to take it off; a light keeps
  its settings ([A light's settings](#a-lights-settings)). **Last
  Light** sets an evening wind-down sunset that climbs softly and runs in reverse to wake you
  ([Parts of the day](../ambient/day-parts.md#last-light-and-bedside-path-light)), and **Borrow a
  Colour** samples colours from a real object or photo into a spilled-paint room flood (also
  drivable from the phone remote's *Match object* camera sampler).
  **Hidden Strip Lights** spills a soft glow out from behind one mapped shelf or picture while
  the object itself stays dark ([Room effects](room-effects.md#hidden-strip-lights)).
  The look *Window light* (in *Looks*, *Facade*, and in *Light*) lays light from a window that is not there
  on a plain wall: a soft, slanted patch of four panes with leaf shadows stirring in it, as the
  sun would throw it at that hour. It is low, pink and stretched in the morning, short and
  white at midday, long and orange before sunset; after dark it is faint street light through
  branches, and about once a minute a car passes outside. Its edges are soft and it stops well
  inside the surface, so it reads as light from every seat. *Animation speed* is how windy it
  is, and with *Move with the music* the branches sway with the bass. Spread over a wall and a
  door with *Share one picture*, the patch falls across both as one.
  The look *Somebody's in there* (in *Looks*, *Edges*) goes on a door's surface: the door turns
  black and warm light leaks out all round it onto the wall, with feet going past under it and a
  party when music plays. It adds a surface behind the door for the light
  ([Light round a closed door](somebodys-in-there.md)).
- **Set up:** *Grid*, *Colour bars*, *Checker*, and *Grey ramp* open on the non-destructive **Tool
  stage** overlay above your running show, leaving what they aligned or measured intact when you
  click away or press `Esc`.
- **Creatures & 3D:** *Mote Pet*, *Dome over Your Mug* (a glass snow dome around one mapped
  surface that swirls when you shake the controller), and perspective-warped 3D illusions (*3D
  Globe*, *Recessed Box Hole*, *Floating 3D Sprite*).

**A tile's menu** (the *...* on the tile under the pointer or the keyboard, or a right-click): every tile (a look, a widget, a room effect, a creature or 3D
illusion, a pattern, the camera, content in the show) offers *Apply to selected surfaces*,
*Apply to all on this projector*, *Add to Ambient scene* (room effects and paint: *Apply
across the whole room*) and *Inspect settings...*; content from a file adds *Make unique* (a
copy with its own settings for the selected surfaces), *Relink file...* and *Open containing
folder*, and content nothing shows can be taken out with *Remove from show*.

## A light's settings

Select a surface with a light on it. The panel on the right has its settings, and each drag is one
Undo step. With several surfaces selected, all their lights change together.

- **Brightness**: how bright it looks. A light burns warmer as it dims, as a lamp on a dimmer does.
- **Warmth**: lower is redder. 1900 K is a candle, 2700 K a lamp and 6500 K daylight.
- **Softness**: how gently it fades.
- **Controllers match this light**: a controller in the hand glows in the light's colour and at its
  brightness, and flickers with the candle. It goes back to its own light when the light leaves the
  wall, and when a cue or a person sets the lamp to something else. *Match this light again* gives
  it back. One light at a time has the controllers.

Cues store the first three, and OSC and MIDI set all four: right-click a slider, or see
[OSC addresses](../reference/osc.md#source).

During the *Evening wind-down* a light warms itself and stays clear, where the rest of the picture
is tinted amber. With *Reduce motion* on, every light holds still.

A show saved with the older flat lights (*White*, *Warm amber*, *Candlelight*, *Daylight*) opens
and looks as it did. They have these settings too.

## A look's own settings

Pick a look on a surface and its settings show *Animation speed*, *Tint* and *Move with the
music*. Some looks have a little more, and only those show it:

- One setting of its own, under its own name: *Starfield* has *How many stars*, from none to
  twice the usual sky. It starts where the look always was, so a show made before it looks the
  same. *Window light* has *Time of day, 0 follows the clock*: at 0 it follows the hour of the
  show, and anywhere from 0 to 24 it holds that hour (13.5 is half past one). *Somebody's in
  there* has *How far the light spills, in % of the door's width*, from 2 to 25. Its OSC address is `/source/<id>/dial`, a number from 0 to 1 over the whole range, and
  right-clicking it offers a reset, MIDI learn and its OSC path like any other setting.
- *Start again*, on a look with a beginning: *Tetris* builds its stack from the first few
  blocks. A look like that starts wherever the show's clock happens to be, so *Start again* runs
  it from its beginning, on the wall too. From another app it is `/source/<id>/restart`, the same
  message that starts a film again.
- The hour of the show: a look that knows the hour draws for it by itself, with nothing to
  set. *Sun shafts* and *Window light* lean the way the real sun does: low on the left in the
  morning, high at noon, low and redder on the right in the evening, from the sunrise and sunset of the place
  the [Ambient scene](../ambient/room-switch.md) is set to (guessed from the time zone until one
  is set). An hour held on the wall for a photograph is the hour it draws for. A render or a
  preview has no hour, and shows the look as it always was (*Window light* at ten in the
  morning, unless its *Time of day* holds another hour).
