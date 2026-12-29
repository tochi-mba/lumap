---
updated: 2026-12-22
related: [picking-surfaces.md, design-on-the-room.md, ../rig/scan.md]
---
# The whole room

Work on the picture of your real room after a scan.

## Whole room

The *Whole room* view shows the room as the camera sees it: the scan's photo, lit by what every scanned
projector is showing. Each surface has its outline and its name where it lands in the room.

**Before you start:** a [scan](../rig/scan.md) of one projector or more. Before that, *View* has only
*Projector*.

1. Open Design, and choose *Whole room* under *View* above the canvas.
2. Click a surface to select it.
3. Drag its corners or side bars (named `<surface> view corner 0..3` and `<surface> view side top/right/bottom/left`). With *Snap* on (`S`), dragged corners and sides catch on the same edges, centre, grid, and other surfaces as in the projector view (hold `Alt` to move freely), and the arrow keys nudge the active handle by 1 projector pixel (`Shift` for 10, `Alt` for 0.1) with one undo step each.
3. Drag its corners onto the real thing in the photo.

**You should see:** the picture on the wall follow the corners you drag, with the photo a moment behind.

**If it goes wrong:**

- A corner is an empty ring: the scan read nothing there. The ring stands where the rest of the surface
  says it is, so check that corner on the wall.
- A corner is missing: a note says so. Choose *Projector* under *View* and move it there.
- A surface shows a warning mark and *No picture*: its file is missing or cannot be read. Click the
  mark to pick the file again. The mark is only in the editor and is never drawn on the projector.
- You want to move a side or a mask: only *Projector* has handles for those.

*View* also lists each extra camera and each audience seat. [The canvas](canvas.md#which-view-am-i-in)
says what each view draws.

## Map with the wall

**Map with the wall** in the *Projector* view of Design. The toolbar has what you
need to fit surfaces to the photo of the wall:

| Button | What it is for |
|---|---|
| *+ Add* | *Add surface*, *Add cut-out* and *Straight screen* |
| *Tools* | [Pick surfaces from the scan](picking-surfaces.md), and *Mappings* |
| *Overlays* | *Wall photo* and the other [layers over the picture](canvas.md#what-is-drawn-over-the-picture) |
| *Snap* (`S`) | Corners and sides catch on real edges |
| *Magnifier* | [Look closer while you drag](corner-pin.md#look-closer-while-you-drag) |
| *Edit on the wall* | The same handles on the wall itself |
| *Hands* | Pinch near a corner on the wall to grab it. It is there while *Edit on the wall* is on: see [Try your hands](../interactive/hands.md). |
| *Show all of it* (`0`) | Puts the zoom back |

### Make a straight screen

*Straight screen* adds the biggest screen that looks upright and rectangular from where the camera
stood, however the projector leans.

**Before you start:** put the camera where the audience sits, and scan.

1. Open *+ Add*, then *Straight screen*.
2. Choose *Clear wall only* for wall with nothing in front of it, or *Whole picture* for all of the
   projector's light. That lights what stands in front of the wall too.
3. Drag the corners by hand if you want them a little different.

### Fit a surface to the scan

*Fit to scan*, in the inspector's *Transform* tab, has four ways. They need a surface with four corners.
With several surfaces chosen, *Fit all to scan* does it to all of them in one step.

| Choose | What it does |
|---|---|
| *Snap to edges* | Moves each side to its own edge in the scan's photo |
| *Make level* | Turns a tilted rectangle level and upright on the scanned wall |
| *Square to the object* | Makes a true rectangle on the wall, from its straight edges |
| *Square as I see it* | Makes a rectangle in the camera's view, for a surface that must look square from the sofa |

*Square, with a checkerboard* is in the menu of a right-click on the surface. It does the same as
*Square to the object* and shows a checkerboard, so you can see on the wall that its squares are square.

### When Snap to edges leaves a side

It looks along the whole of each side for a straight edge near it. It moves a side only when the photo
shows which edge is meant, and says what it did: "Moved 3 sides. Left the top: no clear edge there." A
side stays when:

- two edges are as likely, such as a door and its frame
- the photo is burnt out or stops there
- the scan read too little there
- the other sides fit already

"Already on the edges" means there is nothing to do. One Undo takes it all back.

The camera cannot place an edge finer than about one of its own pixels. With a camera far away that is
several projector pixels. So do the last bit with the arrow keys, or press *Look closer* first.

### When a shadow is in the way

The inspector warns when a place the light cannot reach is right beside an edge of the surface. See
[Where the light cannot reach](focus-map.md#where-the-light-cannot-reach).
