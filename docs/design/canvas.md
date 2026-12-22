---
updated: 2026-12-22
related: [whole-room.md, ../reference/shortcuts.md]
---
# The canvas

Zoom, move around, and edit on the wall itself.

**Canvas**: scroll to zoom, middle-drag or Ctrl-drag to pan. *Zoom in*, *Zoom out* and *Fit* in the bottom-right
corner do it without a wheel (`+`, `-` and `0`), and a piece of the picture always stays in view. `G` toggles a grid in
output space, `S` snapping to edges, centre and grid lines (hold Alt while you drag to move freely).

The grid on the canvas is *Show grid* when you right-click (*Alignment grid on the canvas
(G)*). With *Wall photo* on, *Photo opacity* says how strongly the photo of your wall shows. A small
label in the corner names what is drawn over the picture. *AI zones* there are the places the [AI
Companion](../interactive/companion.md) keeps out of; *Toggle AI dead zones overlay* in the command
palette shows and hides them.

**Edit on the wall**: while not in show mode, output windows draw the same handles as the
canvas and accept the same drags and keys, so you can calibrate while looking at the
surface. *Edit on the wall* in Design's toolbar turns it off. The cursor hides after two seconds
of stillness on an output.

A surface whose corners are dragged past each other (its left corners to the right of its right
ones, as for a picture seen from behind the screen) shows its picture back to front, and so does
the part of a curved surface folded over itself. The projectors draw it exactly as the canvas,
`lumap render --software` and the wall check do.

**Move with the arrow keys**: click a surface and press an arrow to move it by one pixel of the
projector, ten with Shift, a tenth with Alt. With a corner or side chosen (click it, or `Tab`) the
arrows move that instead.

**Copy**: `Ctrl+C` copies the selected surfaces and `Ctrl+V` pastes them on the projector in view;
`Ctrl+D` duplicates them in one go. A new, pasted or duplicated surface lands a little down and right
of one it would cover, and is selected. If you copied a picture or files in another program since,
`Ctrl+V` puts those on the selected surface.

**Delete** (or Backspace) takes away what is shown as selected, and nothing else: the chosen
point of a cut-out, the cut-out, the surfaces outlined on the canvas or marked in the list, or
content nothing shows. A selected surface that is on another projector stays. A projector asks
first, because its surfaces go with it. The line at the bottom says what went, and `Ctrl+Z`
brings it back; a projector's window opens again too. Escape lets go of everything selected. In
Ambient, Interactive and Perform the key deletes nothing.

A **locked** surface lets clicks and drags through to what is under it; select it in the list and
press `L` to unlock it ([what a lock holds](align-lock-order.md#what-a-lock-holds)).

**Right-click on the canvas**: on a surface (it becomes the selection; one already in a
multi-selection keeps the others) the tree's menu plus *Zoom to this surface*, *Bend into a
curve* / *Back to four corners*, *Match source aspect*, *Look closer with the camera*,
*Check alignment on the wall* and *Copy surface*; on a corner *Reset this corner*, *Snap to
the room edge* and *Pin this corner*; on a cut-out point *Delete this cut-out point* and
turning the cut-out inside out; on a pin *Remove this pin*; on empty canvas *+ Add surface
here*, *+ Pick surface here (Magic Wand)*, *Paste surface here*, the grid, snap and scan
overlays, the views and *Fit the view*. Items that need a scan have **Scan this projector** under
them until there is one. On the stage, a projector offers its window,
*Identify this projector*, *Put on a display*, *Scan it with the camera*, blends and *Lights
up in show mode*; empty stage offers *+ Add a projector*, *Make one projector per display*
and blends for every projector. In Rig a projector's card has the same menu plus a name
field, *Test pattern on it*, the wall checks and *Delete this projector*; the Camera card's
menu turns, mirrors, shows and holds the camera and opens the Calibration Studio; an extra
camera's row sets what it is for, renames and removes it. A finished scan's picture and its
found surfaces offer *Review them in Design*, the reveal, an effect, close-ups, Claude and the
picture's layers.
