---
updated: 2026-12-29
related: [../reference/troubleshooting.md, go-live.md, ../ambient/after-a-restart.md]
---
# When something fails in a show

What lumap does by itself when the graphics card, the computer or lumap stops.

In a live show, `B` always turns the wall black and `B` again brings it back, whatever is on the
laptop's screen. Held `B`, `Space` and `Escape` keys do not repeat.

Find what happened. Do the last column first.

| What happened | What lumap does by itself | What you see | What you do |
|---|---|---|---|
| The graphics card stops | Starts itself again with the same show | Often the desktop for a few seconds, then the show | Wait. [More](#the-graphics-card-stops-or-lumap-hangs) |
| The picture stutters | Plays on, and says what is heavy | *The computer is busy: playing at 14 fps* | Close other programs. [More](#the-picture-stutters) |
| A projector's cable comes out | Keeps its window waiting | A red pill, *Projector: unplugged* | Plug it back in. The picture returns by itself |
| A projector is bumped | Nothing until you ask, while the show plays | The picture is beside the real edges | [Put the picture back](#a-projector-is-bumped) |
| The camera goes away | The show plays on | The camera pill says what is wrong | [Bring the camera back](#the-camera-goes-away) |
| A controller is unplugged | Connects it again when it is back | A red pill, *MIDI: unplugged* | Plug it back in. Until then use the keys |
| A film or picture stops | Plays on, and tries a file on this computer again | *No picture:* and its name in the status line | [Look at the message](#a-film-or-a-picture-stops) |
| The computer restarts | Keeps a draft of your edits | The desktop | [Start lumap and go live again](#the-computer-restarts) |

## The graphics card stops, or lumap hangs

lumap starts itself again with the same show, the same projector windows and the same live state. This also happens when
a live show has stood still for 20 seconds. **Blackout** and **Master** are as they were. The cue that was on runs
again from its start, and the status line says so. Edits since the last save come back from the draft.

While it starts, the projector can show the computer's desktop for a few seconds.

lumap does this three times in half an hour at most, once a minute at most for the graphics card, and once in ten
minutes for a show that stood still. After that it does not come back by itself. The wall can stand still, stay dark or
show the desktop.

1. Close lumap, if it is still there, and start it again.
2. After the show, update the graphics driver.
3. Run `lumap logs why` in a terminal to read what happened.

## The picture stutters

The line at the bottom of the editor and live screen says *Smooth*, or how many pictures were missed in the last minute and
what is heavy. When one or more sources keep falling behind, the line names the slowest one as `<Name> is slow here` with
a **Lighter** button beside it. Frame pacing follows the fastest active projector's refresh rate (up to 240 Hz, or 30 fps
while saving power). When a look cannot keep up, the shared step-down ladder eases its update rate on CPU and GPU (full
rate, half rate, or quarter rate) and halves GPU look resolution while keeping its last picture on the wall so films and
cameras stay responsive. Once a look is already at half size and quarter rate, **Lighter** disables itself (unless a screen
share can still lower its capture rate).

1. Close other programs: browsers with video, games, screen recorders.
2. Plug a laptop in.
3. Press **Lighter** beside the slow source, or go to a cue with a lighter look.
4. After the show, change the content that the line named.

## A projector is bumped

With a scan, lumap can put the picture back with the camera. It needs the wall for a moment.

1. Press **Stop all**, and lift the **Blackout** if it is on.
2. Press **Put it back** on the **LIVE LOCK** bar, and stay out of the light. The projector shows dots for two photos.
3. Press **GO** to go on.

If **Put it back** is grey and says to stop the show, but **Stop all** is grey too, a cue you started by hand still has
the wall. Do this instead:

1. Press `Escape` twice. The projectors stay open.
2. In **Rig**, right-click the projector and choose **Did it move?**
3. Press `F10`, and **Re-align** on the line that says it has moved. Then press **Go live now**.

With *Check that the projector has not moved* switched on, lumap also looks by itself while the ambient scene has the
wall and no show plays, and puts a small shift right.

Every surface moves back where it belongs. If the photos cannot tell, nothing changes, and lumap says why. See
[A projector was bumped](../reference/troubleshooting.md#a-projector-was-bumped).

## The camera goes away

The show does not need the camera to play. What stops is what looks through it: hands, people, shadows and the recording. A
film goes on with the last picture until the camera is back.

1. Read the camera pill, and point at it.
2. For a phone, wake it and open its camera app.
3. For a webcam, take the cable out and put it back.

See [A phone camera stops, freezes or shows black](../reference/troubleshooting.md#a-phone-camera-stops-freezes-or-shows-black).

## A film or a picture stops

The surface keeps its last picture, or shows nothing if it had none. A message on the console says why, and stays until you
close it. lumap tries a file on this computer again by itself, and the status line says when it is back. The show does not wait. See
[Content that cannot be shown](../design/media.md#content-that-cannot-be-shown).

## The computer restarts

1. Start lumap and open the show.
2. If it asks *Recover autosave?*, press **Recover** to have your unsaved edits back.
3. Press **Go live**, then **GO** on the cue you want.

A room can also start by itself with the computer. See [Keep the room running](../ambient/after-a-restart.md).

For a computer that only slept, see [If the computer sleeps](go-live.md#if-the-computer-sleeps).

## Make lumap restart itself sooner

Start it with `lumap show show.lumap.toml --restart-on-stall 5`. It then starts again after five seconds of standing still,
outside a live show too.
