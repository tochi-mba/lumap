---
updated: 2026-12-22
related: [corner-pin.md, masks-and-pins.md, library.md]
---
# Surfaces

Add a surface and set how strong, how bright and how much of its content shows.

A **surface** is one shape on a projector that shows content: a wall, a door, the front of a box.

## Add a surface

**Before you start:** a projector in Rig (see [how to add one](../rig/projectors.md)), and Design open.

1. Press *+ surface* above the *Layers* list. The new surface is selected.
2. Drag its corners onto the real thing. [Corner pin](corner-pin.md) says how.
3. Click a tile in the **Library** to put content on it.

**You should see:** the content inside the outline, on the canvas and on the wall.

**If it goes wrong:**

- Nothing is on the wall: see [Nothing on the wall](../reference/troubleshooting.md#nothing-on-the-wall).
- The corners do not move: the surface is locked. Press `L`.

There are other ways to add one: right-click empty canvas for *+ Add surface here*, or let lumap
[find surfaces in the scan](picking-surfaces.md).

## Set how it looks

Select a surface. The inspector has three tabs: *Content* (what it shows), *Transform* (how it sits
and how strong it is) and *Masks & Pins* ([Masks and pins](masks-and-pins.md)). These are in
*Transform*:

| Setting | What it does |
| --- | --- |
| *Visible* | Shows the surface or hides it. |
| *Opacity* | How much of it shows, in percent. |
| *Level* | A brightness trim, in percent. *Even out bright and pale* in the *Tools* menu sets it from the scan. |
| *Blend* | How it mixes with what lies under it: see [Blend modes](#blend-modes). |
| *Layer order* | *Front*, *Up*, *Down* and *Back*, once the show has more than one surface. |
| *Picture shape* | How a photo or a film fits the surface: see [Picture shape](#picture-shape). |
| *Crop* | Shows only a part of the content. Drag the rectangle: what it leaves out is dimmed. *Reset crop* brings all of it back. |
| *Precise* | Each corner by name (*Top left*, *Top right*, *Bottom right*, *Bottom left*), with X and Y in projector pixels. |

## Give it other names

**Also called** takes the names people use for a surface, with commas between them, such as "the
shelf, the big wall". The [AI Companion](../interactive/companion.md) and the Co-Pilot then know which
one you mean.

## Share one picture

One picture can run across several surfaces, as the camera sees them.

**Before you start:** a [scan](../rig/scan.md) of the projectors they are on.

1. Select the surfaces: hold `Shift` and click each one.
2. Right-click the one whose content they shall share.
3. Choose *Share one picture*. The number after it is how many share it.

*A picture of its own* takes a surface out again: it then shows the whole picture by itself.

## Picture shape

A photo is seldom the shape of the surface it is on. *Picture shape*, in the *Transform* tab, says
what happens then:

| Choice | What it does |
| --- | --- |
| *Automatic* | Lets lumap choose what suits the picture. Tall scenes fit themselves without stretching; photos and films fill; cameras and screens stay whole. |
| *Stretch* | Pulls the picture to the surface's shape. Faces get wider or thinner. |
| *Fill* | Covers the surface and keeps the picture's shape. What hangs over is cut off. |
| *Whole picture* | Shows all of the picture in its own shape, with bars beside it or above and below. |

The bars are black, which a projector shows as no light. Beside a picture with a clear background,
such as a logo, they are clear too and hide nothing. On a surface whose blend mode is not
*Normal* they are clear, and what lies under the surface shows there.

A photo or a film you put on a surface starts with *Fill*. A shared window, a Spout picture and the
camera start with *Whole picture*, so nothing of them is lost. A show you saved before this choice
existed keeps *Stretch* and looks as it did.

With *Fill*, drag the *Point to keep in view* onto what must not be cut off, such as a face. It
starts in the middle, a little above half way. The arrow keys move it too, *Reset the point* puts
it back, and what the surface leaves out is dimmed.

*Fit all photos like this* gives every other photo and film in the show the same choice. Each keeps
its own point, and one undo takes it all back. A locked surface stays as it is, and so does one that
shares its picture with others.

What is drawn for the place it is on has no shape to choose: painting with a hand, room effects and
3D illusions. They would miss what they follow.

lumap works out the real shape of a surface from its corners, also when it leans away from the
projector or curves. On a surface that leans a lot it can be a few percent off, and more when it is
turned far to the side. If a face still looks wide there, use *Stretch* with a crop. A window mask
counts as the edge of the surface.

A cue, OSC or MIDI can move from one choice to the next: `/surface/<id>/fit` is 0, 1 or 2, and the
picture glides between them. A cue does not store it by itself.

## Blend modes

The **blend mode** says how a surface mixes with what lies under it:

| Blend mode | What it does |
| --- | --- |
| *Normal* | Covers what is under it. |
| *Brighten (add)* | Adds its light to what is under it. Two bright pictures burn out to white. |
| *Light (screen)* | Adds its light more gently, and never goes past white. |
| *Darken (multiply)* | Only takes light away: white leaves what is under it as it is, black hides it. |
