---
updated: 2026-12-22
related: [projectors.md, edge-blending.md]
---
# Stage view

See every projector to scale, and drag each one onto its display.

**Before you start:** add your projectors in Rig ([Projectors and displays](projectors.md)).

1. Open **Rig**. It opens in **Stage view** by itself; `T` switches it on and off.
2. Find the display you want. Each is drawn with its name, and the one with lumap's own window
   says "(Editor)".
3. Drag a projector onto it. Or click the projector, then click the display.

**You should see:** the projector drawn on the display. Where two projectors overlap, the shared part is
marked with its size, such as *Overlap 384x1080 px*.

Projectors that are not on a display yet wait along the bottom, with a line that says how many. When there
are many, that strip scrolls sideways. Point at a free display to read which projector a click puts there.

Right-click a projector or an empty place for a short menu: see
[Right-click menus in Rig](projectors.md#right-click-menus-in-rig).

**If it goes wrong:**

- The display is missing: check that the projector is on, then press **Look for displays again** in the
  projector's **Placement**.
- A surface shows a warning mark and *No picture*: its file is missing or cannot be read. Click the
  mark to pick the file again. The mark is only in the editor and is never drawn on the projector.
- [The window opened on the wrong display](../reference/troubleshooting.md#the-window-opened-on-the-wrong-display-or-the-pill-says-disconnected)
