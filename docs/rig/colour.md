---
updated: 2026-12-22
related: [edge-blending.md, scan.md]
---
# Projector colour

Match the colour and the light of two projectors that stand side by side.

**Before you start:** both projectors are [on their displays](projectors.md), warm (as a rule of thumb, ten
minutes for a lamp) and in focus.

1. In Rig, click the projector that looks wrong.
2. Open **Colour & white balance** in the right rail.
3. If you have [scanned](scan.md) this projector, press **Measure from white photo**. lumap sets the
   three gains from the photo the scan took with the projector white.
4. Without a scan, set the gains by eye. Too blue? Turn **Blue gain** down a little.
5. Change **Gamma** until the middle greys match the projector beside it.

**You should see:** the same white and the same grey on both.

**Studio only:** this section is open by itself in Studio. In Starter, click its heading to open it.

| Setting | What it does | Leaves the picture as it is |
| --- | --- | --- |
| **Brightness** | Makes the whole picture lighter or darker | 1 |
| **Contrast** | How far apart dark and bright are | 1 |
| **Gamma** | How fast the picture goes from dark to bright in between | 1 |
| **Red gain**, **Green gain**, **Blue gain** | How strong each colour of light is. Setting them until white looks the same on every projector is called **white balance** | 1.00 |
| **Sharpness** | Crisps up a projector that is a little out of focus. Focus the lens first | 0 |

**Reset white balance** sets the three gains back to 1.00 and leaves the rest. It shows once a gain is
something else.

**Mix in linear light** adds layers up the way light does: crossfades stay even, and soft edges keep
their colour. It is off until you switch it on, because see-through layers come out brighter. Look at
the wall after switching it.

**If it goes wrong:**

- **Measure from white photo** is greyed out: scan this projector first.
- The projectors match in the middle but not at the seam: see [Edge blending](edge-blending.md).
