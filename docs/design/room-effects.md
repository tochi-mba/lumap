---
updated: 2026-12-22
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
monsters, Keep your shadow, Snow that settles, Bouncing light, Marble run, Cascade and pool, Bioluminescent
overgrowth, Room wave tank, Perching fireflies; Paint with light (a phone torch, laser
or glow stick), Paint with your hand (pinch to draw, open hand to stop, a fist
held for a second to clear) and the Camera itself. Eight more draw from the scan alone and answer to the room; they are further down this page. The content panel sets effect, tint and speed, or brush, colour,
width and fade; *Clear the paint* (or `/paint/<id>/clear`), which Undo takes back.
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

## Effects fade before the border of the picture

Every room effect fades to nothing before the border of the projector's picture, so its
rectangle does not show. Near the border there is no light at all (about 1.5 % of the picture's
shorter side, a little more for a camera with few pixels), then it rises softly to full light
about 4 % to 6 % of the shorter side in. The border here is where the cameras stopped reading
the picture in the scan; what only a second camera read stays lit. With no scan, or one that
read almost nothing, it is the edge of the picture itself. A dark television or a box that runs
off the side of the picture is not that border, so effects stay lit round it. The fade is one
rule for every effect, the ones to come included. Paint is yours to place and does not fade.

The scan leaves the border of the picture out of the room's edges too, so the effects that
travel along edges, such as *Trace the room*, *Kintsugi* and *Bioluminescent overgrowth*, do
not run round it. One case can still show a line: light that stops along a line bent inwards
because of glare or weak light (see [What counts as an
edge](../rig/scan-details.md#what-counts-as-an-edge)).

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
lamp that drifts, or by a controller standing in the room), *Tesla arcs* (lightning between the
room's corners, ledge ends and peaks, reaching for the controller, which feels a light tap when
one strikes it), *Kintsugi* (waves of molten gold along the room's edges and depth steps, from
the controller or one anchor after another; a trigger starts a new wave) and *Shadow portals*
(the rims of the projector's cast shadows burn and shed embers; with none, the depth steps or
edges stand in). Each moves with the music, keeps off keep-dark clutter, and, with *Live camera
reaction* on, answers to people's shadows too.

## Keep your shadow

The wall is glow-in-the-dark paint. Strike a pose while a ring of light closes round you, step away,
and your shadow stays on the wall. Some seconds later it scratches its head, turns and walks off to
stand in line with everybody who posed before.

1. Put *Keep your shadow* on a projector that has a [scan](../rig/scan.md), with a camera that sees
   the wall. In the dark is best.
2. Stand one step from the wall. Further away, the camera sees you beside your shadow, and both stay.
3. When the ring starts to close, take your pose. Hold it until the light on the wall goes out.
4. Step away.

- **When the ring comes.** By itself when somebody has stood in the light for a moment, then about
  every half minute while people are there. **Big moment now**, or `E`, brings one when you want.
- **How long you hold still.** The light stays on for as long as your camera is late, up to about four
  seconds, so a slow phone camera works too. Who walks through leaves no shape. An arm that waves
  stays where it was the longest.
- ***Speed*** is the countdown: 1 closes the ring in 4 seconds, 2 in 2 seconds, 0.5 in 8. The light
  itself never comes faster, and never twice in 8 seconds. It rises and falls softly and is never
  white. A lower *Intensity* makes it calmer.
- **Several people.** Up to 12 in one pose, also hand in hand. The line on the longest ledge has room
  for 30. After that the first to come go home.
- **Write on the wall.** Move a phone torch over it, or hold a controller's trigger. A controller with a
  place in the room is a lamp: it charges the wall in the colour of its light bar.
- **Nobody there, or no camera.** The shadows of your own shelves and frames stay in the paint. A lamp
  that is not there crosses the wall now and then and charges it again. The ring still closes when
  you ask for it, and keeps nobody.
- **What is kept.** Dark shapes, never a picture of a person. They are in memory only and gone when the
  effect or lumap stops. A show does not save them.

## Effects that play round a controller

*Relief contours*, *Tesla arcs*, *Kintsugi*, *Cascade and pool*, *Bioluminescent overgrowth*,
*Room wave tank*, *Perching fireflies* and *Keep your shadow* play round a game controller that stands in the room. They
run without one too.

- **Give it a place.** While no controller has one, the effect's settings show *Place a controller*.
  Press it, point the controller at the spot where it will stand and pull the trigger. With no
  controller connected, or one that cannot point, click the spot on the canvas.
- **Or just point.** A controller with no place is followed: hold its trigger, and the effect comes to
  where you point until you let go.

A place the camera found always wins over pointing. See
[Controllers as lamps](../ambient/controller-lamps.md) for all of it.

## Settings and the physics effects

A room effect's source also carries four settings, in the project file and live as
`/source/<id>/intensity` (0 to 1, 0.75 when not given), `/source/<id>/audio_react` (how far
the music moves it, 0 to 1, 0.5 when not given), `/source/<id>/respect_clutter` (stay off the
scan's keep-dark clutter, on when not given) and `/source/<id>/camera_react` (let the live
camera add to an effect that works without it, off when not given). They are there for the
effects that read them (*Keep your shadow* and the eight newest effects, whose content panel shows them as *Intensity*,
*Audio reactivity*, *Respect keep-dark clutter* and *Live camera reaction*, each with a MIDI
learn button, under badges for the scan layers the effect reads); the other seven draw the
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
controller with a place on the projector is a fountain, a sun the vines lean toward, a humming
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
About every twenty seconds a ring of light runs out through all of them, on the bar when music plays.

### Big moment now

You do not have to wait for the big moment. Choose a room effect that is on the wall and press **Big
moment now** in its controls. The line under the button says what will happen, and the wall does it
within about a quarter of a second. *Tesla arcs*, *Kintsugi*, *Bioluminescent overgrowth*,
*Room wave tank*, *Perching fireflies* and *Keep your shadow* have the button; an effect with no such moment has none.

| From | How |
|---|---|
| The keyboard | `E` asks every room effect on the wall, also while the show is live |
| A live show | **Big moments** in the console on the right |
| The phone | *Big moment now* on the Room tab, or on the Show tab of a *Show operator* link. A guest's link does not have it |
| MIDI | *MIDI* beside the button, then press the control you want |
| OSC and other apps | `/source/<id>/moment`, or `/show/moment` for every effect on the wall |
| A rule | **+ Big moment** ([Automations](../ambient/automations.md#actions)) |
| A cue | **Big moment with this cue** in the cue's right-click menu ([Cues](../perform/cues.md)). It comes when the fade is over, so the wall is there to see it |

- While it happens the button is grey and says *Happening now.* A second press, or a controller that
  sends a hundred a second, starts nothing new. The same effect answers again after about 3 seconds,
  so the wall never flashes more than three times a second.
- An effect on several surfaces, or on several projectors, does it on all of them together.
- An effect that nothing shows, or a wall that is blacked out, says so and saves no moment for later.
- It changes nothing in the show: there is nothing to undo and nothing to save.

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

What the effects share (glow, light on real edges, afterglow, easing, the clock of big moments) is in
`room_fx/fx_kit.rs` and `paint/light.rs` in `crates/lumap-vision/src`.

A new effect gets the button by a sentence in `crates/lumap-core/src/project/room_moment.rs`. A press
reaches the effect as a trigger pulse and as a beat of `fx_kit::CALLED`, which `BigMoments::step`
answers whatever its own clock says. A test in `lumap-session` fails when an effect with a sentence
does nothing on a press, or when one without a sentence answers.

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
