---
updated: 2026-12-15
related: [cues.md, music.md, show-maker.md]
---
# A list that runs itself

Let the cues follow one another with nobody at the keyboard.

Tick **Then go on by itself** on a selected cue and set *Follow after*: the next cue goes that
many seconds after this one, with nobody pressing GO (a follow-on). A run of such cues is a show on a
timeline: each card shows the time its cue goes instead of its fade, and while the list runs a
clock beside GO says how far in it is, how long it lasts, what plays and when the next cue goes.
**Stop all** (or `/cue/stop`) stops the fade, the cues that would follow and the music; the
look stays as it is and GO carries on with the next cue. **Pause show** (`/cue/pause`) holds the
fade, the next cue and the music exactly where they are, and **Resume show** (`/cue/resume`) lets
them run on from there; a GO ends a pause too. The **Show position** bar beside the clock (or
`/cue/seek <seconds>`) moves the cues and the music together: the cue that is live at that
place goes as if it had gone on time, and the song is moved, not started again. **From the
top** starts again. When
the last cue follows on too, the list loops. A cue goes at the moment it was due, not at the
frame that noticed, so a long list does not drift.
