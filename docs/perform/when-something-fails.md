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
was on the wall runs again from its start, behind a wall that is held black until you bring the
light back (see [The wall comes back black](#the-wall-comes-back-black)). Master comes
back as it was, also when it was moved live. A live show whose picture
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
desktop, and then the show is back, held black. If lumap started itself again less than a minute before, it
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

## The wall comes back black

When lumap stopped without being closed (a crash, a power cut, a restart of the computer) while a
show was live or Blackout was on, the projectors stay black at the next start. A line across the
top of lumap's window on the laptop says why, for example *Blackout was on when lumap stopped
20 minutes ago, so the wall is still black. Press B to bring the light back.* The phone page says
that only somebody at the computer can.

- **To bring the light back**, press `B`, **Blackout** or **Bring the light back** at the
  computer. That is one press, and Blackout is ordinary again from then on.
- **Nothing else lights the wall.** Not a phone, OSC, MIDI, a cue, a rule, a shortcut, the
  playlist or an AI. The show itself goes on behind the black, without its music. A test
  sound that somebody asks for on the phone or in lumap is still heard.
- **After more than a day** lumap asks instead: **Keep it black** or **Bring the light back**. The
  wall is black until you answer.

lumap keeps this in `held-black.toml` beside `settings.toml` on this computer, never in the show,
so a show you send to somebody does not arrive blacked out.

**What clears it.** Closing lumap while a show is live clears it only when you answer lumap's
question with **Stop show & close**, or its question about unsaved work. Windows does not tell lumap
who asked for a close, so one with no answer counts as not yours: `X` twice, `X` with **Allow
closing while a show is running** on, *End task*, an installer, Windows shutting down. The next start
is black then. With no show live and no Blackout on, the next start is never held.

If lumap cannot write that file (a full disk, a folder it may not write to), a line across the top
says so: the next start would then light the wall by itself.

`--restart-on-stall 5` makes that guard act after five seconds, and outside a live show too.
Autosaves go next to the project; on the next open lumap offers to recover one.

- **Live frame rate & busy warning.** The status bar shows the live frame rate and slowest frame
  part (turning warning colour under 30 fps; hovering shows per-part milliseconds and the
  heaviest sources). The show-mode screen says *Smooth*, or how many pictures the projectors
  missed in the last minute and what is heavy; hover it for the numbers. If a live show stays below 20 fps for several seconds,
  the screen and go-live check warn `"The computer is busy: playing at N fps"`.

If a question is in the way when the wall has to go dark, press `B` all the same: in a live show it
always turns the wall black, and `B` again brings the light back. See
[Go live](go-live.md).
