---
updated: 2026-12-20
related: [../reference/troubleshooting.md, ../ambient/after-a-restart.md]
---
# When something fails in a show

What lumap does by itself when the graphics card, the computer or lumap stops.

If the graphics card stops answering (a driver that hangs, a display that reconnects), lumap
starts itself again with the same show, its projector windows and show mode, and says so in
the status line. Edits since the last save come back from the autosave, also in a show that was
never saved: going live writes it first, and what is kept while live goes into it too. The cue that
was on the wall runs again from its start; a song starts with its cue. Blackout and Master come
back as they were, also when they were pressed live: a wall that was blacked out stays dark. A live show whose picture
stands still because lumap is stuck (20 seconds in one part of a frame) comes back in the same way,
at most once in ten minutes. The log names what it was stuck in. An editor with nothing to draw is
never restarted. lumap starts itself again at most three times in half an hour: after that,
starting again is plainly not curing it, so it stops and the log says, in one sentence, that it is
not starting itself again and why. A fault in lumap's own drawing code (not in the graphics card
or its driver) never restarts it, because the same show would only stop it again.

When a projector's cable comes out during a show, the health strip says **Projector: unplugged** in
red, its picture on the console is dimmed and says so too, and the status line no longer counts its
window. Plug it back in and the picture returns by itself. The strip can also say *Projector: off* (no
projector window is open), *Projector: not full screen* (the window does not fill its display) or
*Projector: in a window* (it is not on a display of its own: choose one in Rig). All is well when it
says *Projector: on*. Errors show over the console until you
press **Dismiss**. `Ctrl+S` in a live show that was never saved asks nothing: it saves under the
show's own name beside the show you opened last, or in `lumap` among your documents.

`--restart-on-stall 5` makes that guard act after five seconds, and outside a live show too.
Autosaves go next to the project; on the next open lumap offers to recover one.

- **Live frame rate & busy warning.** The status bar shows the live frame rate and slowest frame
  part (turning warning colour under 30 fps; hovering shows per-part milliseconds and the
  heaviest sources). The show-mode screen says *Smooth*, or how many pictures the projectors
  missed in the last minute and what is heavy; hover it for the numbers. If a live show stays below 20 fps for several seconds,
  the screen and go-live check warn `"The computer is busy: playing at N fps"`.
