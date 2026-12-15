---
updated: 2026-12-15
related: [../rig/scan.md, design-on-the-room.md, looks.md]
---
# Room effects

Light, snow, water and shadows that follow the real shape of the room.

**Room content** (Design ▸ *Library*, filter *Room FX*). Trace the room, Letters, Shadow fill, Shadow
monsters, Snow that settles, Bouncing light, Marble run, Cascade and pool, Bioluminescent
overgrowth, Room wave tank, Perching fireflies; Paint with light (a phone torch, laser
or glow stick), Paint with your hand (pinch to draw, open hand to stop, fist to
clear) and the Camera itself. Eight more draw from the scan alone and answer to the room; they are further down this page. The content panel sets effect, tint and speed, or brush, colour,
width and fade; *Clear the paint* (or `/paint/<id>/clear`).
A room effect's settings (intensity, audio, clutter, camera) and the physics effects are described below.
The panel's *Show on* list puts a room or paint source on one projector or the *Whole room*
(every scanned projector, edited as one). Shadow fill and Shadow monsters lay a soft
backlight where the wall is dark, so a shadow has light to stand in. Paint with your hand
needs the hand tracking models (a `models` folder beside lumap, or `LUMAP_MODELS`).

## Light on the room's edges

After a scan, the **Library** lists the shelves, frames and upright edges that look good lit,
under **Light on the room's edges**. Each is named by what it is and where it is: "Long ledge,
upper left".

1. Point at a row, or move to it with `Tab`. Its outline lights up on the photo of your room and
   on the canvas. With the projector window open, the same place glows softly on the wall. The
   glow goes when you point elsewhere.
2. Click the row, or its outline on the photo, to light the edge. Click again to turn it off.
   Each click is one undo step.
3. Choose how a lit edge looks in its second line: **Soft warm light**,
   **Soft white light**, **Bright white line** or **Drifting colours**.

**All on** and **All off** switch the whole list. The glow never shows while a show runs, a game
plays or a scan is going. While the ambient scene is on the wall, it waits for
**Show on the wall**.

- **Edges lumap is less sure of** stand behind their own button: paint, a shadow, or a place that
  is out of focus. Each says why.
- **Places better left dark** are cables and clutter. You can light them anyway.
- **Yours** on a row means a surface you made already lights that edge. A click selects it.
- **A light you changed** is hidden in **Layers** when you turn it off, not deleted.
- **After a new scan** a lit edge stays lit and keeps its row, also when the new scan misses it.

## Light and relief

Four more draw light on the room's shape from the scan alone,
no camera needed: *Relief contours* (contour lines over whatever stands off the wall, lit by a
lamp that drifts, or by the controller once it is located), *Tesla arcs* (lightning between the
room's corners, ledge ends and peaks, reaching for the controller, which feels a light tap when
one strikes it), *Kintsugi* (waves of molten gold along the room's edges and depth steps, from
the controller or one anchor after another; a trigger starts a new wave) and *Shadow portals*
(the rims of the projector's cast shadows burn and shed embers; with none, the depth steps or
edges stand in). Each moves with the music, keeps off keep-dark clutter, and, with *Live camera
reaction* on, answers to people's shadows too.

## Settings and the physics effects

A room effect's source also carries four settings, in the project file and live as
`/source/<id>/intensity` (0 to 1, 0.75 when not given), `/source/<id>/audio_react` (how far
the music moves it, 0 to 1, 0.5 when not given), `/source/<id>/respect_clutter` (stay off the
scan's keep-dark clutter, on when not given) and `/source/<id>/camera_react` (let the live
camera add to an effect that works without it, off when not given). They are there for the
effects that read them (the eight newest effects, whose content panel shows them as *Intensity*,
*Audio reactivity*, *Respect keep-dark clutter* and *Live camera reaction*, each with a MIDI
learn button, under badges for the scan layers the effect reads); the first seven draw the
same whatever they say.

Four more room effects are simulations that run from the scan alone and answer to the room:
*Cascade and pool* (`waterfall`) rains water down the wall that pools on the scan's level
ledges and lips, runs along them and pours off their ends (faster the deeper the pool) and
over their fronts when full; *Bioluminescent overgrowth* (`shadow_vines`) grows glowing vines
out of the rims of the patches the projector's light never reached (and the room's corners)
that creep along its real edges; *Room wave tank* (`acoustic_ripples`) turns the wall into
water whose waves bounce off the room's edges and ledges, slow over what stands off the wall
and die in its blind spots, only the crests lit; *Perching fireflies* (`fireflies`) settle on
the tops of the ledges and in the corners, the darker the wall the better, and come to flash
together. For all four, *intensity* sets how much there is and how bright, the beat (by
`audio_react`) sends a surge of foam, a bloom of flowers, a wave or tighter flashing, a
controller located on the projector is a fountain, a sun the vines lean toward, a humming
subwoofer or a lantern half the fireflies circle (the Simulated Wall's light pointer stands
in for it), and with `camera_react` on people's shadows and hands deflect the water, shed
pollen from the vines, push waves and scatter the fireflies. With `respect_clutter` on
(the default) nothing of them lights the scan's keep-dark clutter. A controller's value
for one projector's share of a whole-room effect (its speed, its words or any of these) moves
every projector's share.
