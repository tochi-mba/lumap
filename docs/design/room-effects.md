---
updated: 2026-12-20
related: [../rig/scan.md, design-on-the-room.md, looks.md]
---
# Room effects

Light, snow, water and shadows that follow the real shape of the room.

These effects need a [scan](../rig/scan.md), and use the room features it found:

- a **ledge** is the top edge of something that stands out from the wall, such as a shelf or a door
  frame. Snow settles on it. A thin one is called a **lip**;
- a **depth step** is a place where the wall suddenly goes back or comes forward, such as the side of
  a cupboard;
- **keep-dark clutter** is a busy place, such as cables or a full shelf, that looks bad with light on
  it. The effects stay off it.

**Room content** (Design ▸ *Library*, filter *Room FX*). Trace the room, Letters, Shadow fill, Shadow
monsters, Snow that settles, Bouncing light, Marble run, Cascade and pool, Bioluminescent
overgrowth, Room wave tank, Perching fireflies; Paint with light (a phone torch, laser
or glow stick), Paint with your hand (pinch to draw, open hand to stop, fist to
clear) and the Camera itself. Eight more draw from the scan alone and answer to the room; they are further down this page. The content panel sets effect, tint and speed, or brush, colour,
width and fade; *Clear the paint* (or `/paint/<id>/clear`).
A room effect's settings (intensity, audio, clutter, camera) and the physics effects are described below.
The panel's *Show on* list puts a room or paint source on one projector or the *Whole room*
(every scanned projector, edited as one). Shadow fill and Shadow monsters lay a soft pool
of light where the wall is dark, so a shadow has light to stand in. The pool fades to black
well before the edges of the picture, so no lit rectangle shows on a dark wall; stand near
the middle of the projector's light to throw a shadow. Paint with your hand
needs the hand tracking models (a `models` folder beside lumap, or `LUMAP_MODELS`).

*Letters* lets words fall and settle on the ledges. Type your own in *Letters text*; left empty, it
uses the one it comes with (*Default falling poem*).

## Paint on the wall

*Draw with* chooses the brush in your hand: *Torch or laser* (a point of light the camera follows) or
*Webcam hand (pinch to draw)*. *Width (px)* is how thick the line is. *Fade after (s, 0 keeps)* is how
many seconds a line stays; 0 keeps it until you clear it.

## What an effect reads from the scan

The badges over an effect's settings say which parts of the scan it uses, so you know what a better
scan would improve. *Ledges and corners* are the tops and corners that stand out, *Depth* and *Depth
steps* how far things stand off the wall, *Blind spots* what the projector cannot reach, *Light and
dark* how pale the wall is, and *Focus* where the picture is sharp.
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
subwoofer or a lantern half the fireflies circle (the Practice wall's light pointer stands
in for it), and with `camera_react` on people's shadows and hands deflect the water, shed
pollen from the vines, push waves and scatter the fireflies. With `respect_clutter` on
(the default) nothing of them lights the scan's keep-dark clutter. A controller's value
for one projector's share of a whole-room effect (its speed, its words or any of these) moves
every projector's share.

## Colour and big moments

Each effect starts in a colour of its own: warm gold for the fireflies, blue for the water, green for
the overgrowth. *Tint* changes it, and *Reset colour* in its right-click menu brings it back. An
effect already saved in a show keeps the colour it has. If you pick another *Effect* for a source
whose colour you never changed, the colour changes with it.

With music, big moments such as a bloom, a drop on the water or a wave of gold come on the beat at
any *Audio reactivity* above 0. That setting decides how big they are.

*Perching fireflies* flash one after another across the room, and each lights the ledge it sits on.
About every twenty seconds a ring of light runs out across the whole room, on the bar when music
plays: every edge it passes flares and cools down behind it, and every firefly on its way blazes up.

## For developers: see every effect without a projector

This draws the effects in a drawn test room and writes one picture for each effect and scene (silent,
beat, people, three lamps, blank wall), with six moments on it. It also prints the milliseconds a
frame took.

```text
cargo run --release -p lumap-session --features test-sandbox --example room_fx_sheets -- C:/some/folder fireflies --scene beat
```

Leave out the effects to draw them all, and `--scene` to draw every scene. The folder must be outside
the repository. `--at 1,3,6,10,15,20` picks the moments in seconds. `--brightest` takes the brightest
frame up to each moment, so a flash is not missed. `--color 1,1,1` tints every effect the same. Use
`--jobs 1` on a quiet computer for timings you can trust. A new effect in `RoomEffect::ALL` is
included by itself, and nothing of the tool is in a release.

`--against C:/older/folder` says how far each picture is from the one of the same name made earlier,
to check that a change meant to be only faster looks the same. `-- --time` draws nothing: it times
each shared part alone at 960 by 540, the best of twelve runs beside the median. Trust the best on a
busy computer.

### What the effects share

Glow, light on real edges, afterglow, easing and the clock of big moments are in `room_fx/fx_kit.rs`
and `paint/light.rs` in `crates/lumap-vision/src`. An effect makes its `RoomEdges`, `Afterglow`,
`Bloom` and `BigMoments` once, when it is made. A frame then goes in this order:

1. `afterglow.fade(dt, seconds)`, so last frame's light cools before new light goes on.
2. `moments.step(dt, drive.hit())`, true on the one frame a big moment starts.
3. `light::begin(out, width, height)`, which clears the frame to black.
4. `light_edges_near(&mut afterglow, &edges, ..)` where something touches the room, and
   `light_edges_passed` for a wave that takes in all of it.
5. `afterglow.draw(out)`.
6. `light::add` and `light::radial_add` for everything else. They add up where they cross.
7. `bloom.finish(out, 1.0)`, in place of `light::finish` and never as well as it.
8. `nature::apply_clutter_mask`, last.

Four things that go wrong easily:

- Mask the clutter after the bloom. The glow and the lit edges do not know where the clutter is, so
  a mask before them lets light spill back onto it.
- Use `drive.hit()` to decide when something happens, and `drive.beat` or the sound level to decide
  how big it is. `beat` follows *Audio reactivity*, so a test on it never passes at a low setting.
- `render` takes `&mut self`, because the afterglow and the bloom keep their buffers.
- `BigMoments` counts bars of four from the first beat it hears, which may not be the song's own
  first beat.

`fields.anchors.rails()` and `points()` give only what the scan is sure of. A ledge it doubts may be a
shadow or paint, so nothing should land on it. Doubted ones are still in `anchors.ledges` and
`anchors.lips`, with `sure` false.

## Hidden Strip Lights

*Hidden Strip Lights* (Design > *Library*) lights the wall around a mapped shelf, picture, or
surface while leaving the object itself dark with a configurable gap (`Gap`, default `6 px`), as if
LED strip lights were mounted behind it. Configure *Where* (*All round*, *Under*, *Above*, or
*Sides*), *Reach* (`20` to `300 px`, default `110 px`), *Colour* (*Warm white*, *Two colours*, or
*From what it shows*, which samples the average colour of the surface's own content), and *Swell
with music*. When a scan's unreached-shadow mask shows the projector's shadow beside a raised
object, the glow starts past the shadow edge and balances the opposite side so the strip reads
evenly all around.

## Dome over Your Mug

*Dome over Your Mug* (Design > *Library* under *Creatures & 3D*) places a thin glass dome with a
wall-side wooden foot around one mapped object surface (such as a mug on a shelf). Particles stay
inside the dome, occlude behind the object, light up in front, drift along the object's top edge,
and swirl when shaken by a controller, *Shake dome*, musical bars, `/source/<id>/shake`, or a hand
passing through. See [Mote and 3D illusions](creatures-and-illusions.md#dome-over-your-mug).
