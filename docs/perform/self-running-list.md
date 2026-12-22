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
look stays as it is and GO carries on with the next cue. For 10 seconds you can
[take it back](console.md#greyed-out-buttons-and-the-countdown); later, **Start again from here**
starts at the place it was stopped. **Pause show** (`/cue/pause`) holds the
fade, the next cue and the music exactly where they are, and **Resume show** (`/cue/resume`) lets
them run on from there; a GO ends a pause too. The **Show position** bar beside the clock (or
`/cue/seek <seconds>`) moves the cues and the music together: the cue that is live at that
place goes as if it had gone on time, and the song is moved, not started again. **From the
top** starts again. When
the last cue follows on too, the list loops. A cue goes at the moment it was due, not at the
frame that noticed, so a long list does not drift.

## Work on one cue, and the rest stays in time

On a timeline every cue keeps its place in the music while you work on one of them, whether the
show plays or not. The status bar says where the cue went: "Stored at 1:12. The rest stays in
time."

| You | What happens |
|---|---|
| **Keep this look as a new cue** while the show plays or is paused | The cue goes in where the show is, on the bar when one starts within half a second, and leads on to what came next. |
| **Keep this look as a new cue** with a cue selected | It goes in a bar after that cue. |
| **Keep this look as a new cue** with nothing selected | It goes after the end of the show and waits for GO. |
| Delete a cue | The cue before it gets its time. |
| Move or duplicate a cue | It goes between the scenes at its new place, on a bar. |
| Set *Goes at* on a selected cue | It goes that many seconds from the start of the show, as far as the scenes round it. |
| Set *Follow after* | The next scene goes that long after this one. |

Only the opening is different, because something has to start the show: a cue moved to the front,
or the one after a first cue you delete, takes the start.

## Stop for a person

Right-click a cue and tick **Wait here for GO** (or untick *Then go on by itself*). At the end of
that scene the show and its song stand still and the bar says *WAITS FOR GO*. GO runs both on
from there, and every later cue is still where it was in the music.
