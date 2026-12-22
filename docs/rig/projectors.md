---
updated: 2026-12-22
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

## A projector keeps its own display

Windows numbers its displays afresh when one is plugged in, taken away or made by a program, so
*Display 2* may be your laptop tomorrow. lumap goes by the projector itself, not by its number. It
learns which one it is when the projector is on, and keeps that with the show the next time you
save it. The show's file holds only a code made from the projector's details, never its serial
number.

When a projector is off, its window waits. It does not open on your laptop's own screen, on the
display the editor is on, or on a virtual display, unless you choose that display yourself.

When lumap is not sure, it asks on the line above the canvas that says what is on the wall, and on
the live bar during a show:

| What happened | What lumap does | What you can press |
| --- | --- | --- |
| The projector is not there, and another display is free | Waits | Put it on the free display, or **Leave it** |
| The same projector is on another connection | Uses it | **It is right**, or move it to a free display |
| Another projector stands in its place | Uses it | **It is right**, or move it to a free display |
| Two projectors look the same and both changed connection | Uses the nearest | Swap them, or **They are right** |
| The display has another shape, such as 4:3 for 16:9 | Keeps the picture's shape between black bars | **Use the whole display** and scan the room again, or **Leave it** |

During a live show lumap uses no other display by itself. The projector's own display gets its
picture back when it returns. Another projector, another connection, or one of two that look the
same stays dark until you press **Put ... on ...** on the live bar. A picture that is already on a
display stays there.

lumap needs a few seconds to read which display is which. Until then nothing of lumap is on a
display that has just come, so its Windows desktop shows. If Windows does not say which display it
is, lumap waits for your press.

A display that comes back smaller or larger in the same shape needs nothing: the picture still
fits, and lumap says so. While a show runs, a press that would move a picture waits until the show
is stopped. Putting a dark projector on a free display always works.

To know which of two equal projectors is which, press `I`: each shows its name on the wall.

This works on Windows. On a Mac and on Linux lumap goes by the display's name, place and size.
