---
updated: 2026-12-22
related: [whole-room.md, ../reference/shortcuts.md]
---
# The canvas

Zoom, move around, and edit on the wall itself.

The canvas is the large picture in the middle of Design. It shows what a projector shows, with an
outline round each surface.

## Which view am I in?

*View* above the canvas says what you are looking at, and changes it:

| View | What it draws | When it is there | What you can drag |
|---|---|---|---|
| *Projector* | One projector's own picture | Always | Corners, sides, curve points and masks |
| *Whole room* | The room's photo, lit by every scanned projector | After a [scan](../rig/scan.md) | Corners and curve points |
| An extra camera | The room as that camera sees it | After a scan | Corners and curve points |
| An audience seat | The room [from a seat](../interactive/audience-view.md) | After a scan | Corners and curve points |

With more than one projector, the tabs above the canvas choose which one *Projector* shows.
[*Stage view*](../rig/stage-view.md) (`T`) shows all the projectors side by side.

## Mouse and keys

| Do this | What happens |
|---|---|
| Drag a corner, a side or a point | Moves it. With `Alt` it catches on nothing, and pulling past the snap range lets go of a snap line. |
| Drag inside a surface | Moves all of it |
| Hold `Shift` and click | Adds a surface to the ones you chose |
| Drag a box on empty canvas | Chooses every surface it touches |
| Hold `Alt` and click | Goes through surfaces that lie on each other |
| Arrow keys | Move by one projector pixel; with `Shift` ten, with `Alt` a tenth |
| `Tab` | Goes to the next corner, then the sides (on a curve it visits every point) |
| Scroll | Zooms |
| Drag with the middle button, or hold `Space` or `Ctrl` and drag | Moves the picture about |
| `0` | Shows all of the picture again |
| `Shift+2` | Zooms to the selected surface |
| `G` | Shows or hides the grid |
| `S` | Turns *Snap* on or off |
| `L` | Locks or unlocks the surface |
| `Ctrl+D` | Makes a copy of the surface |

[Keyboard shortcuts](../reference/shortcuts.md) has every key.

On a curved surface, tangent handles show only for the selected point (and its owning anchor's arms); other tangents are drawn as small dots so dense grids stay readable. Changing the grid with *Apply patches* resamples the curve so its shape stays put.

## What is drawn over the picture

*Overlays* above the canvas switches layers on and off. They are for you only: a projector never
shows them.

| Overlay | What it shows |
|---|---|
| *Wall photo* | What the projector sees, from its scan. *Photo opacity* says how strongly. |
| *Simulate room optics* | The picture as the room will really show it: see [Focus map](focus-map.md) |
| *Focus map* | Where the picture is sharp |
| *Unreached shadows* | Where the projector's light cannot get to |
| *Room edges* | The edges the scan found |
| *Found surfaces* | The flat places the scan found |
| *AI dead zones* | The places the [AI Companion](../interactive/companion.md) keeps out of |
| *Grid* | A grid over the projector's picture |

A small label in the corner names what is on. All but the grid need a scan or the companion.

## Edit on the wall

With *Edit on the wall* on, the projector windows draw the same handles as the canvas and take the same
drags and keys. So you can stand at the wall and fit a surface while you look at it. In show mode the
handles are never drawn. The pointer hides after two seconds of stillness on a projector.

## Right-click menus

**Right-click on the canvas**, on a row of the *Layers* list or on a card in Rig, and a menu opens.
The menus do not open in show mode or while a game runs. An item that needs a scan is grey until there
is one, with a button under it that starts the scan.

### In Design

| What you right-click | What the menu offers |
|---|---|
| A surface: its view and shape | *Zoom to this surface*, *Bend into a curve* or *Back to four corners*, *Match source aspect*, *Snap to edges*, *Look closer with the camera*, *Check alignment on the wall*, *Copy surface* |
| A surface, after a scan | With four corners: *Square to the object*, *Square, with a checkerboard*, *Square as I see it*. With any shape: *Across the room*, and *Share one picture* when several are chosen |
| A surface: its place in the list | *Duplicate*, *Lock* or *Unlock*, *Bring to front*, *Send to back*, *New group from selection*, *Add to group*, *Fill the whole picture*, *Delete this surface* |
| A corner or a curve point | *Reset this corner*, *Snap to the room edge*, *Pin this corner* (on a curve they say "this point") |
| A point of a mask, or a pin | See [Masks and pins](masks-and-pins.md#what-the-right-click-menus-offer) |
| Empty canvas | *+ Add surface here*, *+ Pick surface here (Magic Wand)*, *Paste surface here*, *Show grid*, *Snap corners*, the views, *Fit the view* |
| Empty canvas, after a scan | *Show found surfaces* and *Show unreached shadows* as well |

A right-click selects the surface. When it is one of several you chose, the others stay chosen. In
*Whole room*, empty canvas offers only *Snap corners* and the views.

### In the stage view and Rig

| What you right-click | What the menu offers |
|---|---|
| A projector in the stage view | *Open its window*, *Identify this projector*, *Put on a display*, *Scan it with the camera*, *Suggest blends from overlaps*, *Lights up in show mode* |
| Empty stage | *+ Add a projector*, *Make one projector per display*, *Suggest blends for every projector* |
| A projector's card in Rig | The same as in the stage view, and *Rename it*, *Test pattern on it*, *Did it move?*, *Check it for glare*, *Delete this projector* |
| The camera's card in Rig | *Look through the camera*, *Turn the picture left*, *Turn the picture right*, *Mirror the picture*, *Hold it open*, *Mark it busy for another app*, *Refresh the camera list*, *Open the Calibration Studio* |
| The row of an extra camera | *Use it for*, *Rename this camera*, *Remove this camera* |
| The picture of a finished scan | *Review them in Design*, *Play the room on the wall*, *Try an effect on the wall*, *Sharpen the unsure spots*, *Fix the scan with Claude*, and the picture's layers |

## Why a picture is back to front

A surface whose corners are dragged past each other (its left corners to the right of its right ones)
shows its picture back to front. So does the part of a curved surface that is folded over itself. The
projectors draw it as the canvas does. That is how you make a picture that is seen from behind a
screen.
