---
updated: 2026-12-15
related: [../reference/troubleshooting.md, ../ambient/after-a-restart.md]
---
# When something fails in a show

What lumap does by itself when the graphics card, the computer or lumap stops.

If the graphics card stops answering (a driver that hangs, a display that reconnects), lumap
starts itself again with the same show, its projector windows and show mode, and says so in
the status line. Edits since the last save come back from the autosave. A cue list that was
running is not resumed: press GO.

`--restart-on-stall 5` relaunches the process if the render loop stops beating for five
seconds. Autosaves go next to the project; on the next open lumap offers to recover one.

- **Live frame rate & busy warning.** The status bar and show-mode screen show the live
  frame rate and slowest frame part (turning warning colour under 30 fps; hovering shows per-part
  milliseconds and the heaviest sources). If a live show stays below 20 fps for several seconds,
  the screen and go-live check warn `"The computer is busy: playing at N fps"`.
