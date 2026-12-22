---
updated: 2026-12-22
related: [room-switch.md, ../rig/alignment.md, ../rig/scan.md]
---
# If the projector is knocked

Have lumap look, now and then, whether the picture still lands where it was scanned.

**Before you start:** the projector has to be [scanned](../rig/scan.md), and the camera has to stand where it stood
for the scan. An [ambient scene](room-switch.md) has to be up.

**Warning:** the check lights the whole wall white, and then black, for a few seconds. That is why it is off until
you ask for it.

## Turn it on

1. In the **Ambient** workspace, open **Timing, style & daylight**.
2. Tick *Check that the projector has not moved*.

You should see a line under the tick that says when it waits, and why.

While the scene is up, lumap checks about every ten minutes. It waits while the wall is blacked out, while the room
rests or sleeps, between 23:00 and 5:00, in the [quiet hours](room-switch.md#quiet-hours) (also when you lifted
them), and while the scene draws nothing.

## When it finds something

- **A small slide:** up to 20 pixels is put right by itself, and a message says so.
- **A bigger one:** lumap hides the pieces on that projector and asks *The projector was bumped. Put the picture back?*
  **Put it back** does that from two photos. **Choose new places** offers new places for your pieces.
  **Leave it where it is** closes the question and moves nothing. The pieces stay hidden until you tick
  *Piece visible* or undo it. Older guides call these **Re-fit**, **Redesign** and **Ignore**.
- **Something in the light:** after three checks in a row lumap asks about it. **Scan again** fits your pieces to the room
  as it is now. **It stays there** leaves them, and stops the checks of that projector until its next
  scan.

Somebody sitting in the light, or a cat, moves nothing.

## Related

- [Alignment](../rig/alignment.md#when-the-projector-moves-later): put a moved picture right at any time
- [A projector was bumped](../reference/troubleshooting.md#a-projector-was-bumped)
