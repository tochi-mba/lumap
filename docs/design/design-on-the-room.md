---
updated: 2026-12-22
related: [room-effects.md, ../interactive/audience-view.md]
---
# Design on the room

Lay one picture over the whole room, across every projector.

A *room view* lays content over the camera's picture of the room instead of one projector's picture. So
one picture runs across every surface and every projector, with the joins where the camera sees them.

## Put one picture over the room

**Before you start:** a [scan](../rig/scan.md) of every projector that shall take part.

1. Open Design's **Library** and find *Design on the room*.
2. Choose the content in *Room view of*. It starts on *Edges of the room*, which is made for this.
3. Press *Put it over the whole room*.

**You should see:** one picture across the room, each projector showing its own share.

**If it goes wrong:**

- One projector shows nothing of it: it has no scan. Scan it, select the room view's surface and press
  *Lay over every scanned projector*.
- A patch stays dark: the camera never saw that part of the wall. Move the camera and scan again.
- You want it gone: press *Take it off the room*, in the same place.

A surface that shows a room view ignores its own corners. Its opacity, level, blend mode, masks and
layer order still work.

## Light the edges of the room

*Edges of the room* is a soft light that runs along the edges the scan found. Its settings are:

| Setting | What it does |
|---|---|
| *Edges from* | Which projector's scan the edges come from |
| *Line colour* | The colour of the lines |
| *Light speed* | How fast the light runs. 0 holds it still. |

## Paint your own picture for the room

Content for a room view is laid out as the camera sees it. So a picture that you paint over the camera's
own photo lands on the room where the camera saw it.

1. Save the show and scan. The photo is `camera.png`, in the folder `<show>.scan/<projector>` beside the
   show.
2. Paint over a copy of it in any program. Keep its size, and paint black where no light shall fall.
3. Add the picture with *Add media...*.
4. Choose it in *Room view of* and press *Put it over the whole room*.

## How it works

Every scanned projector gets a surface whose picture is bent through its scan. The surface is divided
into small cells. Where the room steps back, such as at the edge of a cupboard, the cells that cross the
step are left out, so content does not smear over it. The content panel says how many cells each
projector draws and leaves out.

Patches the scan could not read (gloss, blur, a small shadow) are filled from the readings round them,
but never across a step. Wall the camera never saw at all is not guessed at. It stays dark.

## In the project file

<!-- check-docs: fragment -->
```toml
[[sources]]
id = "edges"
kind = "room_edges"
projector = "left"   # the projector whose scan photo the edges come from
color = [0.84, 1.0, 0.25, 1.0]
speed = 1.0

[[sources]]
id = "room-edges"
kind = "room_view"
content = "edges"    # any source but another room view
```

The speed of the light is also `/source/<id>/speed`. `lumap render` reads the scans that each output's
`scan` names, and draws room views the same way.
