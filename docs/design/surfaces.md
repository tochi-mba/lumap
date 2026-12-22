---
updated: 2026-12-22
related: [corner-pin.md, masks-and-pins.md, library.md]
---
# Surfaces

Add a surface and set how strong, how bright and how much of its content shows.

A **surface** puts a source on an output. Add one with *+ surface* (an output must be
selected or exist). Where another surface already has exactly that shape, a new one or a duplicate lands
24 pixels down and right of it, so both can be seen.

**Opacity** and **Level** (both in percent; Level is the brightness trim that *Balance
levels* sets), **blend mode** and **crop** are in the inspector's *Transform* tab. Drag the crop rectangle on the preview: what it leaves out is
dimmed, the crop reads in percent, and *Reset crop* goes back to the whole picture.
*Precise* has each corner by name (*Top left*, *Top right*, ...) with its X and Y in
projector pixels.

*Crop preview* is that picture with the rectangle on it. Under *Arrange* are the buttons that line a
surface up, turn it and move it in front or behind.

**Also called** takes the names people use for a surface, with commas between them, such as "the
shelf, the big wall". The [AI Companion](../interactive/companion.md) and the Co-Pilot then know which
one you mean.

Surfaces can share one picture, so that it runs across all of them. *A picture of its own* takes a
surface out again: it then shows the whole picture by itself.

## Picture shape

A photo is seldom the shape of the surface it is on. *Picture shape*, in the *Transform* tab, says
what happens then:

| Choice | What it does |
| --- | --- |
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
