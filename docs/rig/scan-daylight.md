---
updated: 2026-12-15
related: [scan.md, scan-details.md]
---
# Scan in daylight

Scan a bright room with the slower, careful scan.

**Scanning in daylight.** In a sunlit room the camera exposes for the dark things, so pale
walls and doors sit near the top of its range and the projector adds only a few levels to them:
a normal scan cannot tell its stripes apart there and leaves them unread. (A pixel counts as
reached when the projector's 8 to 64 px stripes actually switch it above sensor noise on both
axes, so dark wood still reads while shadows that merely glow with bounced light are marked not
reached.) A *careful* scan reads
them. It photographs each stripe slowly (it waits 1.8 s after the camera shows the pattern, then
takes the median of seven frames, which leaves noise and a stray late frame out), reads
stripes that differ by as little as three levels, leaves out the finest three stripe pairs, and
keeps places that read only the coarse stripes, each known to within a band up to 32 projector
pixels wide. It takes a few times as long: about a minute and a half to several minutes a
projector, with the time left on the sheet. A scan turns careful by itself once the white and
black photos show a bright room where much of the projection is washed out (the header then
shows *careful, for daylight*); tick *Scan carefully (slower, for daylight)* under *Scan the
room* to ask for it whatever the room, or press *Try again carefully (slower, for daylight)* when a scan fails. A
careful scan of a projector that already has a scan, from the same camera and place, is laid
over it: it fills the places the earlier scan could not read, and the finer reading of a place
wins where both read it. The lab asks for one with `{"careful": true}` on `/lab/scan`. If daylight or a room lamp shifts
smoothly during a scan (seen in the per-pair sum-rule check growing over several pairs, or as a
large instant smooth shift), lumap retakes black and white in place and records the
nearest-in-time baseline snapshot while keeping the opening baseline for the closing comparison.
