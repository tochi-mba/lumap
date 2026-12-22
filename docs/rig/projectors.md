---
updated: 2026-12-20
related: [stage-view.md, edge-blending.md, ../design/corner-pin.md, ../ambient/after-a-restart.md]
---
# Projectors and displays

Tell lumap which projector is plugged into which display.

An **output** is one projector. Create them from the welcome screen (*Create 1 projector*, or as
many as there are displays besides the editor's, starts a new show with one on each, placed and
full size) or with *Add a projector* in Rig.

The guided way is **Light up my wall** on the welcome screen: it puts a warm light on the projector
and asks whether your wall glows ([Light up your wall](../get-started/first-light.md)).

- **Placement** ties an output to a monitor. *Fill monitor …* sets size and position from the
  OS; *Use current window position* takes the preview window where you dragged it. Placed
  outputs open borderless and always on top. Unplaced ones open as draggable previews.
- **Identify** (`I`) flashes every output's id, size and a colour on its projector for three
  seconds.
- **Put last night's show back on the wall**, on the welcome page, opens each projector on the
  display it was on last night, found by name or else by its size. A projector that is off
  waits for its own display and starts when it is turned on; it never opens on another screen.
  See [The next evening](../ambient/after-a-restart.md#the-next-evening).
