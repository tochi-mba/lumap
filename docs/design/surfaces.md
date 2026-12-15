---
updated: 2026-12-15
related: [corner-pin.md, masks-and-pins.md, library.md]
---
# Surfaces

Add a surface and set how strong, how bright and how much of its content shows.

A **surface** puts a source on an output. Add one with *+ surface* (an output must be
selected or exist).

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

## Blend modes

The **blend mode** says how a surface mixes with what lies under it:

| Blend mode | What it does |
| --- | --- |
| *Normal* | Covers what is under it. |
| *Brighten (add)* | Adds its light to what is under it. Two bright pictures burn out to white. |
| *Light (screen)* | Adds its light more gently, and never goes past white. |
| *Darken (multiply)* | Only takes light away: white leaves what is under it as it is, black hides it. |
