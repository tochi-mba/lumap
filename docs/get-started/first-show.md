---
updated: 2026-12-30
related: [first-light.md, window.md, wall-sim.md, ../rig/projectors.md, ../rig/edge-blending.md, ../design/design-on-the-room.md, ../perform/cues.md, ../reference/troubleshooting.md]
---
# Your first show

From opening lumap to a mapped wall, three cues and a live **GO** fade in about ten minutes.

**Note:** For the fastest guided setup, start with [Light up your wall](first-light.md) first. Use this
page when you want to build a show by hand. A projector is optional: without one, the
show plays in the **Practice wall** preview.

## Before you start

- lumap installed and open on your computer (see [Light up your wall](first-light.md#install-lumap)).
- A projector plugged in as an extended display, or no projector yet if you want to practise on
  screen.

## Part 1: Open the demo show

1. On the welcome screen, click **Start from the demo** (which uses two projectors with a blended
   overlap), or tick **One projector only** for a single wall.

![The welcome screen with Start from the demo and One projector only.](../images/welcome.png)

**You should see:** the editor open with a ready-made show so you have a surface to move right away.

**If you do not:** close any earlier message box and press **Menu > Home** to return to the welcome
screen. See [Troubleshooting](../reference/troubleshooting.md).

## Part 2: Set up your projectors in Rig

1. Open the **Rig** workspace along the top.
2. If you have more than one display connected, click **Use every display**. With one screen, click
   **Add a projector** instead.
3. Press `I` to flash each projector's name on its wall so you know which output goes where.

![The left output showing a blended edge and alignment markings.](../images/left.png)

**You should see:** one projector card per display, listed in **Rig**.

**If you do not:** press the Windows key and `P` together and choose *Extend*. If the projector
still does not appear, see [Projectors and displays](../rig/projectors.md) and
[Troubleshooting](../reference/troubleshooting.md).

## Part 3: Fit the surface in Design

1. Open the **Design** workspace along the top.
2. Press `G` to turn on the alignment grid overlay.
3. Click the surface on the canvas and drag its four corners onto your real wall. Use the arrow keys
   to nudge the selected corner into place.

![The alignment grid overlay drawn across a mapped surface.](../images/overlay-grid.png)

**You should see:** the picture corners lined up with the edges of your wall while editing. The
grid never shows during a live show.

**If you do not:** make sure the surface is not locked, and check that the projector's display is
switched on. See [Troubleshooting](../reference/troubleshooting.md).

## Part 4: Put a look on the surface

1. In **Design**, open the **Library** tab.
2. Open **Looks**.
3. Click a look to put it on the selected surface.

![A sample of built-in looks rendered at one moment.](../images/generators.png)

**You should see:** the surface animating with the look you picked, with no media files needed.

**If you do not:** click the surface first so lumap knows where to place the look. See
[Troubleshooting](../reference/troubleshooting.md).

## Part 5: Build three cues in Perform

1. Open the **Perform** workspace along the top.
2. Click **Keep this look as a new cue** to store cue 1.
3. Switch back to **Design**, pick a second look, return to **Perform** and click
   **Keep this look as a new cue** to store cue 2.
4. Change the look or surface brightness once more, then click **Keep this look as a new cue** to
   store cue 3.
5. Press `Space` to run **GO** and fade from cue 1 to cue 2.

![The lumap editor open on the demo show.](../images/editor.png)

**You should see:** three cues listed in **Perform**, with cue 2 fading in smoothly when you press
`Space`.

**If you do not:** make sure you are not still typing inside a text field, because `Space` types a
space there instead of triggering **GO**. See [Cues and GO](../perform/cues.md).

## Part 6: Go live and save

1. Press `F10` to open the go-live check.
2. Press `F10` again to lock the show and open the projector outputs.
3. Press `B` to test blackout, then `B` again to return to the wall.
4. Press `Escape` twice to leave show mode.
5. Press `Ctrl+S` to save your show as a `.lumap.toml` file.

**You should see:** the show locked cleanly during live playback, instant blackout on `B`, and your
show saved on disk.

**If you do not:** read any warning line in the go-live check before pressing `F10` a second time.
See [Go live](../perform/go-live.md) and [Troubleshooting](../reference/troubleshooting.md).

## What you made and where next

You now have a mapped surface, a built-in look, three cues and a saved show you can play with
`Space`.

- Scan your room automatically with a camera: [Scan the room](../rig/scan.md).
- Add songs and build cues to the beat: [Music](../perform/music.md).
- Control the show from a phone: [Phone remote](../interactive/phone-remote.md).
- Leave a calm scene running between shows: [The ambient scene](../ambient/room-switch.md).
- Blend overlapping projectors: [Edge blending](../rig/edge-blending.md).
- Span one picture across the whole room: [Design on the room](../design/design-on-the-room.md).
