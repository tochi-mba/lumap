---
updated: 2026-12-15
related: [room-effects.md, ../interactive/audience-view.md]
---
# Design on the room

Lay one picture over the whole room, across every projector.

**Design on the room** (Design ▸ *Library* ▸ *Design on the room*). A *room view* lays content over
the camera's picture of the whole room instead of one projector's pixels: pick the content in
*Room view of* and press *Put it over the whole room*; *Take it off the room*, in the same place, undoes it. Every projector with a scan gets a surface that
shows its share, warped through its scan's camera-to-projector map, so one picture runs across
every surface and every projector, the joins where the camera sees them. Content for a room view
is laid out in camera space: an image the size of the camera's picture (`<show>.scan/<projector>/camera.png`
is a good thing to paint over) lands on the room where the camera saw it. A surface that shows a
room view draws through the scan and ignores its own corners (*Let me move it myself* in its
inspector gives it the content without the scan, and corners to drag); its opacity, level, blend mode,
masks (in camera space) and layer order still apply. Where the room steps back (the edge of
anything standing in front of the wall) the cells of the warp that straddle a jump of more than
about 14 camera pixels are left out, so content does not smear across the step; the content
panel says how many cells each projector draws and leaves out. Patches the scan could not read
(gloss, blur, a clipped highlight, a shadow) are filled from the readings around them, up to
about 80 camera pixels across, so content runs over them instead of leaving black squares; a
fill never reaches across a step, and the surfaces the scan finds are fitted to real readings
only. Wall the camera never saw at all (behind something standing in front of it, or in the
projector's own shadow) is not guessed at: a room view leaves it dark. A projector without a scan shows nothing of a room view. *Edges of the room* is content made for it: the room's edges found in
the scan's photo with the projector dark (`black.png`), with a soft light running along them;
its panel sets which projector's scan, the line colour and the speed of the light
(`/source/<id>/speed`, `0` holds it still). In a project file:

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

`lumap render` reads the scans named by each output's `scan` and draws room views the same way.
