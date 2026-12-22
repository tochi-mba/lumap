---
updated: 2026-12-22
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

When the graphics card is taken away without lumap stopping (the driver resets, the card is
unplugged, or a display that goes to sleep takes it along on some drivers), nothing can be drawn
on it again, so lumap starts itself again in the same way within about a second, with the same
limits. Until it does, a projector keeps the last picture it was given or goes black, as its
driver decides; while the new lumap opens, for a few seconds, the projector shows the computer's
desktop, and then the show is back. If lumap started itself again less than a minute before, it
waits out that minute first, with the wall standing still. Once it has started itself again three
times in half an hour it stops trying: the wall stays as it is and the log says so in one
sentence. Close lumap and start it again yourself, and update the graphics driver.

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
  missed in the last minute and what is heavy; hover it for the numbers. A look that gives fewer
  than 24 pictures a second for about a second is named in both places, for example `Aurora is slow
  here`. It slows only itself: films, cameras and the other looks keep moving. Hover it for how
  many pictures a second it reaches, and put a lighter look in its place if it stutters. If a live show stays below 20 fps for several seconds,
  the screen and go-live check warn `"The computer is busy: playing at N fps"`.
