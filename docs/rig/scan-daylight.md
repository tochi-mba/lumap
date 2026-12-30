---
updated: 2026-12-22
related: [scan.md, scan-details.md]
---
# Scan in daylight

Scan a bright room with the slower, careful scan.

**Before you start:** close the curtains and switch off the lamps that shine on the wall, as far as you can. After dark
an ordinary scan is quicker and finer.

1. In Rig, on the scan card, tick **Scan carefully (slower, for daylight)**.
2. Press **Scan the room**.
3. Stay out of the light until it is done. The sheet shows how long is left.

**You should see:** *careful, for daylight* at the top of the scan sheet.

You can leave the tick off: a scan turns careful by itself when the room is so bright that much of the projection is washed
out. When a scan fails, **Try again carefully (slower, for daylight)** is there too.

| | An ordinary scan | A careful scan |
| --- | --- | --- |
| Time for one projector | About a minute with a webcam | Two or three times as long, and more with a slow camera |
| Finest stripes | Read | Left out |
| Places known only roughly | Left out | Kept, to within up to 32 projector pixels |

**If it goes wrong:**

- [The scan fails in daylight](../reference/troubleshooting.md#the-scan-fails-in-daylight)
- Some places are still washed out: darken the room and scan carefully again, with the camera in the same place. The new
  scan fills the holes of the old one.

<details>
<summary>How it works</summary>

In a sunlit room the camera exposes for the dark things, so pale walls and doors sit near the top of its range and the
projector adds only a few levels to them. An ordinary scan cannot tell its stripes apart there and leaves them unread. A
pixel counts as reached when the projector's 8 to 64 px stripes actually switch it above sensor noise on both axes, so
dark wood still reads, while shadows that merely glow with bounced light are marked not reached.

A careful scan photographs each stripe slowly: it waits 1.8 s after the camera shows the pattern, then takes the median of
seven pictures, which leaves noise and a stray late picture out. It reads stripes that differ by as little as three levels,
leaves out the finest three stripe pairs, and keeps places that read only the coarse stripes.

A careful scan of a projector that already has a scan, from the same camera and place, is laid over it. It fills the places
the earlier scan could not read, and the finer reading of a place wins where both read it.

If daylight or a room lamp shifts smoothly during a scan, lumap photographs black and white again in place, and goes by the
one nearest in time. Before white and black are taken, lumap holds a steady half-lit grey picture for about a second
(**Letting the camera settle**) and balances the widest stripe pair so it lights about half the projector, preventing
auto-exposure from swinging sharply between wide stripes. If the camera never holds within 2 %, the scan continues and
notes that brightness kept changing.

The lab asks for a careful scan with `{"careful": true}` on `/lab/scan`.

</details>
