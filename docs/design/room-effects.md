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
monsters, Snow that settles, Bouncing light, Marble run, Cascade and pool, Bioluminescent
overgrowth, Room wave tank, Perching fireflies, and the ten [room wonders](#ten-room-wonders)
(Rising tide to Thunderstorm); Paint with light (a phone torch, laser
or glow stick), Paint with your hand (pinch to draw, open hand to stop, a fist
held for a second to clear) and the Camera itself. Nine more draw from the scan alone and answer to the room; they are further down this page. The content panel sets effect, tint and speed, or brush, colour,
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
- A light you changed is hidden in **Layers** when you turn it off, not deleted.
- **After a new scan** a lit edge stays lit and keeps its row, also when the new scan misses it.

## Light and relief

Four more draw light on the room's shape from the scan alone, with no camera needed:

- *Relief contours* draws the wall as a glowing map: lines round whatever stands off the wall,
  coloured by height. Two low hills wander over it, and now and then the whole land heaves;
- *Tesla arcs* throws lightning between the room's corners, ledge ends and peaks. Now and then one
  bolt sets off the next until the whole room is one web;
- *Kintsugi* pours molten gold along the room's edges and depth steps. It cools slowly behind the
  front, and two pours that meet flash;
- *Shadow portals* burns the rims of the projector's cast shadows, which shed embers, and gates
  tear open in the wall. With no shadows, the depth steps or edges stand in, and a bare wall always
  has a gate.

Each moves with the music, keeps off keep-dark clutter, and, with *Live camera reaction* on, answers
to people's shadows too. With no scan, each draws a figure of its own.

## What each controller does

When the camera knows where your controllers are, each one does something different at its own place,
in the colour of its light. Several work at once.

| Effect | Where the controller is | When you pull its trigger |
| --- | --- | --- |
| *Trace the room* | Comets start at the nearest edge | A front of light runs out over the edges |
| *Kintsugi* | Gold in its colour flows out | A new pour starts, and the ones before it go on |
| *Relief contours* | A hill rises under it and lights the lines | A ring of light runs out |
| *Tesla arcs* | Lightning leaps to the other controllers and the nearest corners | It strikes them all at once |
| *Letters* | Letters are pushed aside and take its colour | Letters are blown away, and words find their way back |

A controller feels a light tap when its trigger does this, and when a bolt strikes it. A trigger
pulled on a controller nobody has located still does something: the room answers for it.

*Tesla arcs* strikes now and then, it does not flicker. A bolt swells in a tenth of a second, lights
the room's own edges near it, strikes once or twice more, fainter, along the same path, and fades
over about half a second. *Intensity* and loud music bring strikes more often and brighter, never
faster: the wall never flashes more than three times a second, however hard it is driven and at any
speed. A trigger or *Big moment now* brings a strike at once; asked again within a third of a
second, the bolt that is there gets brighter and no flash is added. Several *Tesla arcs* in one room
strike together or take turns, so between them they keep the same limit. With *Live camera
reaction* on, some bolts go to the top of whoever stands in the light, a raised hand first.

## Effects that play round a controller

*Relief contours*, *Tesla arcs*, *Kintsugi*, *Cascade and pool*, *Bioluminescent overgrowth*,
*Room wave tank*, *Perching fireflies* and *Christmas room* play round a game controller that stands in the room. They
run without one too.

- **Give it a place.** While no controller has one, the effect's settings show *Place a controller*.
  Press it, point the controller at the spot where it will stand and pull the trigger. With no
  controller connected, or one that cannot point, click the spot on the canvas.
- **Or just point.** A controller with no place is followed: hold its trigger, and the effect comes to
  where you point until you let go.

A place the camera found always wins over pointing. See
[Controllers as lamps](../ambient/controller-lamps.md) for all of it.

## The room comes apart

*The room comes apart* draws your room as thousands of points of light, exactly on top of itself.
Then the points let go of the wall, drift and swirl, are pulled together into a shape that bursts,
and every one of them falls back onto the place it came from. When the last one lands, the edges of
the room flash. It takes about 40 seconds, and no two rounds are the same:

- the points **lift off**, the nearest things first;
- or a **doorway or a picture frame** swallows them, if the scan found one;
- or they **pour off the shelves** like sand and heap up on the floor, if the scan found shelves;
- or a **wind** carries them off sideways.

It needs no camera, no controller and no music. Darken the room for the best result.

- **With music**, the beat pushes the points, a loud passage makes the flow faster, and the turns of
  the story wait for the beat.
- **With controllers** placed in the room, the points near each one circle it in the colour of its light.
  Hold a trigger to pull them in tight. Let go, or shake the controller, to throw them off. With several
  controllers, each has its share. A controller thuds softly when a crowd of points lands round it. An
  Xbox controller cannot tell that it is shaken.
- **With *Live camera reaction* on**, people's shadows push the points aside.
- **With no scan**, a drawn room comes apart in place of yours. On a bare wall, drifts of stars do.
- **Big moment** (*Big moment now* or `E`): breaks the room apart immediately into points (or bursts the gathered shape) and brings every point back home to the pixel.
- **Moved projector or camera**: if alignment drift is detected after the scan, the panel warns that the projector or camera has moved while letting the effect keep running.
- **Safety and frame budget**: every live frame passes through `LandingGuard` (outer border cleared to black, large pale-wall areas capped below white, and a sliding 3 Hz flash limit on transitions). The point ceiling defaults to `40,000` points at a third of `1920x1080` (`640x360`); `point_budget_for_8ms` scales the ceiling down from a real laptop timing measurement when hardware benchmarks are recorded.

Its settings are above the ones every room effect has:

| Setting | What it does | Address |
| --- | --- | --- |
| *The room's own colours* | On, each point has the colour of its place, made stronger. Off, *Tint* and *Second colour* are used | `/source/<id>/room_colors` |
| *Second colour* | The second of your two colours | `/source/<id>/second_r`, `second_g`, `second_b` |
| *How wild* | From a slow drift to a storm | `/source/<id>/wildness`, 0 to 1 |
| *How many points* | From about 3,000 to 40,000 | `/source/<id>/points`, 0 to 1 |
| *Stays apart for* | How long the room is out of its place each round | `/source/<id>/apart_seconds`, 4 to 90 |

## Settings and the physics effects

A room effect's source also carries four settings, in the project file and live as
`/source/<id>/intensity` (0 to 1, 0.75 when not given), `/source/<id>/audio_react` (how far
the music moves it, 0 to 1, 0.5 when not given), `/source/<id>/respect_clutter` (stay off the
scan's keep-dark clutter, on when not given) and `/source/<id>/camera_react` (let the live
camera add to an effect that works without it, off when not given). They are there for every room effect, whose content panel shows them as *Intensity*, *Audio reactivity*,
*Respect keep-dark clutter* and *Live camera reaction*, each with a MIDI learn button, under badges
for the scan layers the effect reads. An effect shows only the settings it uses, with a short hover
hint saying what each one changes. A negative or non-finite *Speed* is clamped so every room effect
holds still instead of running backwards.

Five effects are simulations that run from the scan and answer to the room.
For all of them, *Intensity* sets how much there is and how bright, *Audio reactivity* how
strongly they answer the music, and with *Respect keep-dark clutter* on (the default) nothing of
them lights the scan's keep-dark clutter. With no scan, no music and no controller they still run
by themselves.

- **Snow that settles** (`snow`) falls in three depths and piles up in soft drifts on the ledges,
  with icicles under them. A beat makes the drifts puff and the icicles ring. Every 15 to 22
  seconds a gust blows the snow across the wall. It settles on people's shoulders.
- **Cascade and pool** (`waterfall`) falls in sheets from ledge to ledge and fills a glowing pool
  on each. A beat sends a band of white water down. Every 17 to 24 seconds a flood comes down over
  every ledge.
- **Room wave tank** (`acoustic_ripples`) turns the wall into water. Rings of colour bounce off the
  room's edges, which light up where a wave strikes them. Every 14 to 21 seconds a great ring runs
  in to one point and bursts back out.
- **Bioluminescent overgrowth** (`shadow_vines`) grows along the room's edges and curls out over
  the wall, with leaves and flowers. A beat runs light up the stems. Every 15 to 22 seconds a wave
  of bloom opens every flower it passes.
- **Perching fireflies** (`fireflies`) settle on the tops of the ledges and in the corners, the
  darker the wall the better, and come to flash together.
- **Glass Lagoon** (`glass_lagoon`) fills the lower wall with calm aqua water, drifting caustics and
  a gently swelling water line while glossy glass bubbles rise from real ledges and pop at the
  surface. Ledges under water catch a wet highlight; dry ledges above grow short grass with dew.
  Upper-wall ribbons of cyan and leaf green drift from one soft light at the upper left, fading to
  black before the border. A big moment sends a shoal of bubbles from every ledge at once. Find it
  by searching *frutiger aero*, *aero*, *2000s*, *glossy*, *bubbles* or *aqua*. It contains no
  saturated red, holds brightness under two thirds of full light (half on a pale wall), and limits
  each block of the wall to at most a quarter of full light per second of real time. It runs with
  no scan, no camera and no music. Note: on a very dark wall where the camera cannot reliably spot
  people, the people mask can miss someone standing in front of the beam.

With *Live camera reaction* on, people's shadows part the water, shut the flowers, push waves and
scatter the fireflies. Snow always watches the camera. A controller's value
for one projector's share of a whole-room effect (its speed, its words or any of these) moves
every projector's share.

## What each controller does in the simulations

Every controller the camera has located changes the effect round it, in the colour of its light bar.
Several work at once. On the Practice wall the light pointer stands in for one.

| Effect | Round the controller | Its trigger |
| --- | --- | --- |
| Snow that settles | The snow swirls round it and melts near it | Blows a gust away from it |
| Cascade and pool | The water parts round it and carries its colour down | Throws up a fountain |
| Room wave tank | It drops waves of its colour, in a pattern of its own | Makes a big splash |
| Bioluminescent overgrowth | The stems wind round it and flower in its colour | Bursts its flowers |
| Perching fireflies | Half of them circle it | Nothing more |

A controller gives a light tap when its own splash, gust or burst goes off, and when another
controller's wave reaches it in the wave tank.

## Ten room wonders

Ten more effects that only work because lumap knows your room. Each has a quiet state that can run
all evening, and a moment that comes by itself every 12 to 40 seconds. A pull of a located
controller's trigger brings the moment on at once. Pick one in **Design > Library** (filter
**Room FX**), or change a room effect you already have with **Effect** in its content panel.

| Effect | What you see | What it uses of the room | The moment |
|---|---|---|---|
| **Rising tide** | Glowing water at the foot of the wall, with light playing in it. | Edges, ledges | The wall floods. Foam climbs the edges, light falls through the surface, and a school of fish or a whale swims past. Puddles stay on the shelves and drip. |
| **Blueprint** | A glowing pen draws your room, with arrows, notes and lengths in pixels. | Edges, ledges, corners, depth | The finished drawing lights up and unfolds toward you. |
| **Laser sweep** | A thick sheet of laser light crosses the wall and bends over what stands out. The outline burns behind it and cools. | Depth, ledges, edges | A second sheet crosses the first, and they flare white where they meet. |
| **Creeping frost** | Ice grows from the corners and the shadows, along the edges, then thaws. A sparkle travels through it. | Corners, blind spots, edges, ledges | It all freezes at once, and white light cracks out along every fern. |
| **Sunlit window** | Golden sun through a window that is not there, with leaves moving outside and dust in the light. | Depth, ledges, edges | Somebody or something goes past: a cat, a walker, birds, a balloon, a bicycle. |
| **Hanging lanterns** | Glowing paper lanterns hang under the shelves and sway. | Ledges, depth, edges | A gust sets them swinging one after another, and the shadows swing with them. |
| **Peekaboo** | Creatures look out from behind the shelves and out of the shadows, and blink. | Ledges, blind spots, depth | They all come up, in a wave across the room. |
| **Corner cobwebs** | Webs hang in the real corners and under the shelf ends, with glowing dew. | Corners, ledges, edges | A spider lets itself down and stops at the shelf below. |
| **Black hole** | A black hole with a glowing disc in the emptiest part of the wall. Stars stream into it. | Edges | It swells, pulls the lines of the room into it, then collapses in a burst. |
| **Thunderstorm** | Clouds, moonlight on the edges, and rain that breaks on your shelves and drips off them. | Depth, edges, ledges | Lightning strikes something in the room, and every real thing throws a shadow. |

**Warning:** Thunderstorm lights the whole wall in sudden flashes. Two flashes are always more than
half a second apart, whatever *Speed* says. Do not use it with anyone who is sensitive to flashing
light.

All ten have the same settings as the effects above: tint, speed, *Intensity*, *Audio reactivity*
and *Respect keep-dark clutter*. With music, each answers the beat in its own way: the laser flares,
the lanterns get a push, the frost creeps on, and a loud beat can start a flood or a strike.
*Live camera reaction* works for two of them: hands and shadows melt the frost, and the creatures in
Peekaboo duck when someone comes near.

Located controllers take part, and each one does something of its own, however many there are:

- **Rising tide**: the water heaps up under each controller and follows it.
- **Blueprint**: each is marked with a cross and its number, and a line measures it to the nearest
  real edge.
- **Laser sweep**: each holds an upright laser line in its light bar's colour, bent by what it crosses.
- **Creeping frost**: each keeps a patch of wall warm.
- **Sunlit window**: the dust glitters round each of them.
- **Hanging lanterns**: the lanterns lean toward the controllers near them. A trigger also pushes the
  nearest ones hardest.
- **Peekaboo**: the creatures share their looks between the controllers, and all turn to one whose
  trigger is pulled. They duck from one held close.
- **Corner cobwebs**: each lights the silk near it from behind. A trigger drops the spider nearest
  that controller, and a spider runs from one that comes close.
- **Black hole**: each has a hole of its own, up to four, and a trigger swells that one. Bring two
  close and they circle each other and merge into a bigger one. Move them well apart and they part.
- **Thunderstorm**: lightning strikes the controllers in turn, and the shadows are thrown away from
  the one it hit.

Hanging lanterns, Peekaboo and Corner cobwebs need a shelf, a corner or a shadow to start from. If the
scan found none, they show nothing or very little.

## Effects to play with

Five effects are made to be played with, by people, by controllers and by the music. All of them run
by themselves too, with nobody in the room.

- **Bouncing light**: balls of light fly about the room. What one strikes lights up in its colour, and
  the light runs on along the edge. Now and then they wind together into one point and burst.
- **Marble run**: glass marbles roll along the ledges and light them. Now and then one sets off a
  cascade. A wall with next to nothing to roll along gets a run of its own, drawn in light.
- **Shadow fill**: your shadow opens onto a sky of moving colour and stars, and rings of light run off
  it. In an empty room two dancers of light have the wall.
- **Shadow monsters**: your shadow grows fur, horns and one face. Its eyes follow what moves, and its
  mouth opens on the beat. Now and then everybody roars. In an empty room a small choir hops about.
- **Shadow portals**: see [Light and relief](#light-and-relief) above.

The big moment comes every 12 to 20 seconds, on the bar when music plays.

**With controllers.** Once lumap has [found a controller in the
room](../rig/controllers.md#locate-controller), each one does something of its own, in the colour of its light:

| Effect | What each controller is | Its trigger |
| --- | --- | --- |
| Bouncing light | a bumper that knocks balls away and gives them its colour | blows the balls off |
| Marble run | a cannon that shoots marbles of its colour | shoots a handful |
| Shadow fill | a dancer, and people near it take its colour | the dancer leaps |
| Shadow monsters | a monster, and every eye looks at the nearest controller | the monster roars |
| Shadow portals | a gate held open round it | blows embers out of the gate |

A controller gives a light tap when a ball knocks it, and when its own trigger sets something off.

**With a camera.** The camera sees you about a tenth of a second late. So the light on somebody who
walks is put a little ahead of them and trails behind like smoke, and balls turn away just before they
touch you. The soft pool of light on a dark wall takes the colours of the tint, but it always reads as
bright to the camera as before, because the camera needs that light to find your shadow. With no
camera watching there is no pool. To keep bright effect light off people and faces, *Shadow fill* and
*Shadow monsters* hold a person's shadow mask briefly through dropped camera frames (about 0.4 s in
real time, avoiding rapid flicker) and strip effect light inside the shadow grown by a safety margin
(about 3 cm on a typical wall projection), leaving no pixel there brighter than the steady backlight
pool (or black when there is no backlight). When two projectors reach the same spot, the second does
not yet coordinate with the first projector's shadow.

## Steer the river

Move a tracked controller through the room to stir the projected current. The light flows around
features found by the scan.

## Stillness grows

Stay still in the scanned room to let the projected growth gather. Moving breaks up the growth
near you.

## A second ago

Move in front of the projector to see rings trace where you have just been. The effect uses the
tracked silhouettes and fades the older positions.

## Your things go for a walk

*Your things go for a walk* (`lumap_vision::room_fx::things_walk`) shines a soft plain white
light inside the real outline of found room objects, fades the home spot dark over at least `0.6` s,
and walks a feathered colour photo cut-out on two short legs of light along the nearest level ledge
or the foot of the wall before climbing home. With two or more walkers, alternating return rounds
swap their home spots.

- **Clean cut-outs:** automatic candidates need a confidence score of at least `0.35` and at least
  `1 %` of the projector frame; `may_walk` accepts a per-outline override (`Some(true)` for *This
  one may walk*, `Some(false)` for *This one stays*). Each outline is pulled inward by `2 px` and
  feathered by `2 px`, gently brightened so dark objects stay visible, given a thin rim line, and
  never drawn larger than its real size.
- **Safety:** fades in and out over `2` real seconds, caps peak light at two thirds on dark/mid
  walls and one third on pale walls, limits block brightness rises and beat hops within `3` Hz, and
  stays black on people, keep-dark clutter, and the border of the projector's light.
- **Not yet wired here:** `ThingsWalk` is mounted in `lumap-vision` but not yet hooked into a
  `RoomEffect` variant, Library tile, or the canvas right-click menu (*This one may walk* / *This
  one stays*) in `lumap-app`.

## Keep a shadow

*Keep a shadow* (also referred to as *Keep your shadow*) paints the wall in glow-in-the-dark light.
A ring of light closes for 4 seconds while everyone holds still, the wall fills softly with light
(holding until a delayed camera has seen it), and when the light fades back down each person's
shadow stays dark on the glowing wall. New poses lie over older, fainter ones.

After about 9 seconds each kept figure scratches its head, turns sideways, and walks off to stand
in line along the longest level ledge (or along the foot of the wall when there is no ledge) at a
fifth of its height. Up to 12 people are taken in one pose and up to 30 figures stay in memory; when
the line is full, the oldest figure walks off. Kept outlines live only in memory and are forgotten
when lumap closes.

- **Without a camera:** the room's own shadows stay. A crossing lamp sweeps the wall now and then
  and charges it, located controllers charge it in their own colours from where they stand, and a
  held trigger or a torch writes on it.
- **Camera expectations:** everything drawn comes from shapes already taken, never the live mask
  of the moment, so the effect's whole picture stays inside what the camera expects and kept dark
  shapes are never re-detected as people.
- **Safety:** the charging wash rises slowly (`0.8` s), falls slowly (`1.3` s), never starts twice
  within `8` real seconds regardless of *Speed* or repeated triggers, and caps light below pure
  white (`0.94` effective channel ceiling, `0.92` on the closing ring and hot tint). Press `E`, use
  **Big moment now**, or send `/source/<id>/moment` to start a ring by hand.
- **Not yet wired here:** a separate pool-only mode, configurable countdown/count/walk-off controls,
  and saving kept outlines inside the show file are not part of this build.

## Christmas room

*Christmas room* dresses your own room in light. Strings of small lights run along the shelves, round
the door and the picture frames, and hang in curves between them. Garlands and icicles hang from the
ledges, and snow settles on them and slides off now and then. A tree with a star stands where the wall
is barest. It needs no camera and no controller. Without a scan the strings hang from the top of the
picture.

| Setting | What it does | In a show file and live |
|---|---|---|
| *Christmas lights* | *Warm and golden*, *Coloured lights* or *White and icy* | `christmas_mood`: `golden`, `coloured` or `icy` |
| *Falling snow* | how much snow falls and lies, 0 for none | `christmas_snow`, 0 to 1, 0.6 when not given |
| *Tree of light* | a tree where the wall has room for one | `christmas_tree`, on when not given |
| *Christmas visitors* | every few minutes a sleigh far off, a robin on a shelf or a present that jumps | `christmas_visitors`, on when not given |

- **With a controller**: a small ring of lights in its own colour turns where it stands. Pull its trigger to
  hang a bauble of that colour under it. The baubles stay while the effect runs, up to 24; the next one takes the
  place of the oldest. A pull near a shelf also shakes the snow off it.
- **Big moment now**: the room goes dark for a breath, the star catches, the light runs down the tree
  and out along every string, and it snows gold. It also comes by itself every five to ten minutes, and
  at midnight on Christmas Eve by this computer's clock if the effect is on the wall then.
- **With music** the light chases along the strings.
- **In quiet hours**, or while the room rests, the lights sink to a glow and nobody comes by. Midnight
  on Christmas Eve still comes, softly.

## Colour and big moments

Each effect starts in a colour of its own: warm gold for the fireflies, blue for the water, green for
the overgrowth. *Tint* changes it, and *Reset colour* in its right-click menu brings it back. An
effect already saved in a show keeps the colour it has. If you pick another *Effect* for a source
whose colour you never changed, the colour changes with it.

With music, big moments such as a bloom, a drop on the water or a wave of gold come on the beat at
any *Audio reactivity* above 0. That setting decides how big they are. Room effects share the same
beat gate as looks, so they answer at most three beats a second and their bar energy eases instead
of stepping at bar lines or silence.

*Perching fireflies* flash one after another across the room, and each lights the ledge it sits on.
About every twenty seconds a ring of light runs out across the whole room, on the bar when music
plays: every edge it passes flares and cools down behind it, and every firefly on its way blazes up.

### Big moment now

You do not have to wait for the big moment. Choose a room effect that is on the wall and press **Big
moment now** in its controls. The line under the button says what will happen, and the wall does it
within about a quarter of a second. *Tesla arcs*, *Kintsugi*, *Bioluminescent overgrowth*,
*Room wave tank*, *Perching fireflies* and *Christmas room* have the button; an effect with no such moment has none.

| From | How |
|---|---|
| The keyboard | `E` asks every room effect and look on the wall, also while the show is live |
| A live show | **Big moments** in the console on the right |
| The phone | *Big moment now* on the Room tab, or on the Show tab of a *Show operator* link. A guest's link does not have it |
| MIDI | *MIDI* beside the button, then press the control you want |
| OSC and other apps | `/source/<id>/moment`, or `/show/moment` for everything on the wall that has one |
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

`cargo xtask shelf-film fireflies --out C:/some/folder` films one effect, or one look by its name, for the
Shelf, a page of things to get that is planned and not there yet. Every film has the same drawn practice
room, camera and light, somebody walking through, eight silent seconds that loop, a poster and a note of how
often it flashes. It needs an `ffmpeg` with `libx264`, which the one that comes with lumap does not have.
For a thing in `shelf/<id>/` leave out `--out` and the film goes beside its `thing.toml`; the `[film]` part of that file says what to
show (see the top of `crates/lumap-session/examples/shelf_film/film.rs`). `cargo xtask check-shelf-films`
names the films that are missing, too heavy or older than their thing.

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

`room_fx/fx_kit.rs` also provides `FadeEnvelope` with `FADE_IN_SECS` and `FADE_OUT_SECS` (both
`2.0` seconds) for a shared way in (`ease_in_out`) and way out (`ease_out`) applied to the finished
straight-alpha frame. Reversing mid-fade continues smoothly from the current level. Blackout calls
`cut_black()` to drop to black on the same frame without waiting two seconds.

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

*Dome over Your Mug* (Design > *Library* under *Creatures & 3D*) stands a glass snow globe on a
wooden foot round one mapped object, such as a mug on a shelf. Its snow lies on the object's own
top edge and flies up when you shake a controller, press *Shake dome*, set `/source/<id>/shake` or
pass a hand through it.
See [Mote and 3D illusions](creatures-and-illusions.md#dome-over-your-mug).

## Fade the Room

*Fade the Room* (Design > *Library*, under *Light* and *Room FX*) uses a dark room scan to shine
inverse-coloured light across the wall so real colours drain toward black and white and, in *Blank*
mode, pale doors and darker walls sink toward an even grey mist.

- **Measured colours or fallback**: when a scan includes `wall_return.bin` (measured by the six
  plain colour photos at the end of a scan), *Fade the Room* uses that 3x3 colour-return map
  directly. Older scans without `wall_return.bin` still work by falling back cleanly to the scan's
  colour photo and showing a plain-English note suggesting a fresh scan.
- **Settings**: *How far* (*Colour*, *Black and white*, or *Blank*; default *Black and white*),
  *Time to fade* (`5` to `120 s`, default `40 s`), *Light level* (`20` to `80 %`, default `45 %`),
  and *People keep their colour* (on by default; shines plain soft light on people seen by the
  camera). Each setting has a parameter address under `/source/<id>/` (`fade_stage`,
  `fade_seconds`, `fade_light_level`, `people_keep_colour`) and supports undo and MIDI learn.
- **Safety and ambient light**: the level stays between `20` and `80 %` (never full white) with
  fades of five seconds or longer so nothing flashes. When the scan's black frame is too bright, a
  warning reminds you to close the curtains. Do not look into the projector.
