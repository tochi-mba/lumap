---
updated: 2026-12-22
related: [cues.md, music.md, show-maker.md]
---
# A list that runs itself

Let the cues follow one another with nobody at the keyboard.

A cue that goes by itself after the one before it is a **follow-on**. A run of them is a show on a
timeline. The [show maker](show-maker.md) makes such a list for you.

## Before you start

- Two [cues](cues.md) or more.
- **Perform** open, with **Cue list** chosen at the top left.

## Make the list run by itself

1. Click the first cue's card.
2. Tick **Then go on by itself**.
3. Set **Follow after**: how many seconds until the next cue goes.
4. Do the same for each cue, but not for the last.
5. Press **GO**.

You should see a time on each card in place of its fade, and a clock beside **GO** that runs.

**Tip:** tick it on the last cue too, and the list starts again from the top when it ends.

## Pause it, move it, stop it

| Button | What it does | OSC address |
|---|---|---|
| **Pause show** | Holds the fade, the next cue and the music where they are | `/cue/pause` |
| **Resume show** | Lets them run on from there. GO does too, and goes to the next cue | `/cue/resume` |
| **Show position** | Drag the bar to move the cues and the music together. The show moves when you let go | `/cue/seek 90`, in seconds |
| **Stop all** | Stops the fade, the cues that would follow and the music. The look stays, and GO goes on with the next cue | `/cue/stop` |
| **From the top** | Starts again at the first cue. It is there when the list has stopped | none: send `/cue/<id>/go` with the first cue's id |

## Stop for a person

1. Right-click a cue in the list.
2. Tick **Wait here for GO**.

At the end of that part the show and its song stand still, and the bar says *WAITS FOR GO*. GO runs both on
from there. Every later cue is still where it was in the music.

## Work on one cue, and the rest stays in time

You can change one cue without moving the others, also while the show plays. The status bar says where the
cue went: "Stored at 1:12. The rest stays in time."

| You | What happens |
|---|---|
| Press **Keep this look as a new cue** while the show plays or is paused | The cue goes in where the show is, or on the start of a bar when one is close |
| Press it with a cue selected | It goes in a bar after that cue |
| Press it with nothing selected | It goes after the end of the show and waits for GO |
| Delete a cue | The cue before it gets its time |
| Move or duplicate a cue | It goes between the scenes at its new place, on a bar |
| Set **Goes at** on a selected cue | It goes that many seconds from the start of the show, as far as the scenes round it |
| Set **Follow after** | The next scene goes that long after this one |

Only the opening is different, because something has to start the show. A cue you move to the front takes the
start. So does the cue after a first cue you delete.
