---
updated: 2026-12-15
related: [../rig/several-cameras.md, ../design/design-on-the-room.md]
---
# Looks right from the audience's seat

Make a picture line up from where people sit.

A *room view* (see [Design on the room](../design/design-on-the-room.md)) lays one picture
over the whole room as a camera sees it. Normally that camera is the main one, standing wherever
the scan needed it. A second camera put where the audience sits can be the eye instead: then the
picture lines up across corners, boxes and doorways from that seat.

1. In Rig's *Camera* card press *+ Add camera*, pick the *Device*, set *Purpose* to *Audience
   view* and *Save camera*. Put that camera at the audience's eye height, seeing the wall.
2. *Scan the room*. Every camera that takes part photographs the same patterns, so the extra
   camera adds no projector time; its scan is kept in `<show>.scan/<projector>/views/<camera>/`.
   The scan sheet lists the *Participating cameras*.
3. Put content across the room (Design ▸ *Library* ▸ *Design on the room*). Room views now warp
   through the audience camera's scan instead of the main camera's.
4. In Design the *View* switcher lists the audience camera: pick it to see and drag surfaces as
   that seat sees them. Areas only the extra camera saw are hatched.

What can go wrong: a projector the audience camera did not see in the scan falls back to the main
camera's view; an audience camera that is unplugged at show time changes nothing that is already
mapped, because the warp comes from its scan, not its live picture. The phone remote does not show
the audience's view. More on cameras in [Camera vision](../rig/camera.md).
