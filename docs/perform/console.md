---
updated: 2026-12-21
related: [cues.md, go-live.md]
---
# The Perform console

Every button you run the show with, and why one is greyed out.

## Perform

Perform is the console. Its layout:

- Across the top, the **safety bus**: **GO** (`Space`, which only does GO in Perform or a live
  show), **Back**, **Stop all**, *Next: 3 · Finale* (what GO fades to), the running clock with
  pause and position when the list runs itself, *From the top*, and the fade bar. After a stop,
  *Take it back* and *Start again from here* are here too. On the line
  under it: **Blackout** in a live show (*End blackout* while on; before it, the one in the top bar), **Master**, **Music level**, the VU
  meter and the **GO guard**. Then a small monitor of every projector that is on, and health
  pills: *Camera* (when the show has one), *MIDI*, *OSC*, *Remote*, *Sound* (when the show has
  songs) and *Power* (when power saving is on). Click a pill to open the *Control* tab.
- The left rail: **Cues** and **Layers**. *Cues* holds *New cue* (*Cue name*, *Fade*, *Store this
  look*), *Countdown*, the **Recording** card and the *Running order*: one card per cue, with its
  own *GO* and a *live* pill on the one that is live. Select a card to rename it, to set when it
  *Goes at* on a timeline, *Save what is on now into this cue* or *Delete cue*.
- The right rail: *Room ambient* (folded), then two tabs. **Show** has the **Music** card and the
  **Setlist** card. **Control** has **Keyboard**, **Phone remote**, **Control from other
  apps (OSC)**, **Camera** and **MIDI**.

## Greyed-out buttons and the countdown

**What greys out and why.** Hover a greyed-out button to see the reason:

- *GO*: *No cue to fade to* (no cues, or the last cue is live: GO a cue's own *GO* to go back),
  or *Held by the GO guard: a doubled press does not skip a cue*. The guard holds only the big GO
  and `Space`; a cue card's own *GO* and *Back* always work.
- *Back*: *There is no cue before this one*.
- *Stop all*: *Nothing is running*. It stops the fade, the cues following on, the countdown and
  the music; the look stays, and GO carries on with the next cue.

**Stopped by mistake?** For 10 seconds after *Stop all*, **Take it back** stands beside it: the
fade, the cues, the countdown and the music go on from where they were. It is there however the
show was stopped, from the phone or a controller too, and goes once you press GO. After that the
bar says *Stopped at 1:42* for a show on a timeline: **Start again from here** starts the cues and
the music at that place, and *Show position* picks another place first, without changing the wall.

**The countdown.** Tick *Countdown* on the Cues tab, set how long it is *lasting* and what it is
*saying* (*Show starting* if left empty). The first GO then counts down on the projectors
instead of fading: GO reads *GO NOW (8 s)*, a pill shows the message and the seconds left, and
*Cancel countdown* stops it. Pressing *GO NOW* skips the rest of the countdown. GO of one cue,
from the cue list, the phone or a controller, also ends the countdown, and the show stays on
that cue.
