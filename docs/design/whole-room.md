---
updated: 2026-12-22
related: [picking-surfaces.md, design-on-the-room.md, ../rig/scan.md]
---
# The whole room

Work on the picture of your real room after a scan.

## Whole room

**Whole room** (Design, once any projector has a scan). The toolbar's one *View* switcher
chooses what the canvas shows: *Projector* is one projector's own picture, and once a scan
exists it also lists *Whole room*, each extra camera and each audience seat (before a scan
they are not listed: there is nothing to draw them from). *Whole room* shows the room as the
camera sees it: the scan's photo, lit by what every scanned projector is showing, with each
surface outlined where it lands in the room and named. Click a surface to select it, and
drag its corners there or back in the projector's own picture (pick *Projector* in *View*), where
its sides and cut-outs have handles too. The picture is redrawn a few times a second. An empty
ring is a corner where the scan read nothing: it stands where the rest of the surface says it is, so
it is less exact than the others. Check it on the wall.

## Map with the wall

**Map with the wall** (Design). The toolbar is in groups: *+ Add* (a surface, a cut-out, a
straight screen), *Tools* (what works on the scan's wall photo, and *Mappings*), *Overlays*,
*Snap*, *Magnifier*, *Edit on the wall* and *Show all of it*. *Wall photo* (in *Overlays*) draws what the
projector sees over the canvas (slider for strength). With snapping on (S), corners and sides
snap to real corners and edges.
*+ Add ▸ Straight screen* adds the biggest screen that looks upright and rectangular from
where the camera stood, however the projector leans: *Whole picture* squares up the whole
projection (what stands in front of the wall is lit too), *Clear wall only* keeps to wall with
nothing in front of it. Put the camera where the audience sits before scanning, then fine-tune
the corners by hand if you like.
*Tools ▸ Find surfaces* shows what the scan found as dashed outlines: click one to leave it out,
then *Use these* makes a surface on each of the others. *Tools ▸ Pick Surface*: click anything on the photo to outline
it, then *Make a surface* or *Cut it out of* the selected surface. The strip of the tool in use,
the found areas and the *How sharp it will look* pill are stacked in the canvas's top-left corner,
so none covers another. *Hands* appears beside *Edit on the wall* while that is on: pinch near a
corner on the wall to grab it, and [*Try your hands*](../interactive/hands.md) shows whether the camera sees you. A quad surface's inspector also offers the *Fit to scan* menu:
*Snap to edges* (moves each side to its own edge in the scan's photo, see below), *Make level*
(squares a tilted rectangle to real horizontal and vertical on the scanned wall), *Square to
the object* (a rectangle on the wall itself from its straight edges, also as *Square, with a
checkerboard* so you can see on the wall that its squares come out square), and *Square as I see
it* (a rectangle in the camera's view, for surfaces meant to look square from the sofa). With several
surfaces chosen, *Fit all to scan* does it to all of them in one step.

*Snap to edges* looks along the whole of each side for a straight edge near it. It moves a side only
when the photo shows which edge is meant, and says what it did: "Moved 3 sides. Left the top: no
clear edge there." A side also stays when two edges are as likely (a door and its frame), when the
photo is burnt out or stops there, when the scan read too little, and when the other sides fit
already. "Already on the edges" means there is nothing to do. One Undo takes it back. The camera
cannot place an edge finer than about one of its own pixels: with a camera far away that is several
projector pixels, so do the last bit with the arrow keys, or press *Look closer* first. The same item is in
the menu of a right-click on the surface. There it says before you press how many sides will move
("Snap to edges: 2 sides will move"). Point at it and the canvas shows those sides dashed at their new
place, with "stays" on the others, and the tooltip says how many projector pixels each one goes. It is
greyed out, with the reason, when the photo tells of no side. Afterwards the surface's *Transform* tab
keeps the line that says what was done, until you change something else.

The inspector warns whenever an
unreached shadow sits right beside one of the surface's edges
(`/lab/scan/<id>/unreached.png`).
