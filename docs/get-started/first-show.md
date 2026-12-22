---
updated: 2026-12-22
related: [first-light.md, ../design/surfaces.md, ../perform/cues.md, ../perform/go-live.md]
---
# Your first show

Put a moving look on your wall, store three cues, and fade between them live.

You do every part by hand here, so you learn where things are. If you only want something beautiful on
the wall, use [Light up my wall](first-light.md) instead: it asks one question a page.

## Before you start

- lumap is installed ([how to install it](first-light.md#install-lumap)).
- A projector is joined to the computer, switched on and pointed at a wall. Press the Windows key and
  `P` together, and choose Extend.
- You do not need a camera.
- **No projector?** You can still do all of it. The show then plays in the
  [Practice wall](wall-sim.md), a small window over the editor. It opens by itself, or with the
  **Practice wall** button above the canvas. Leave out "Light the projector".

## Open lumap

1. Start lumap. The welcome screen opens. If you see something else, choose **Menu > Home**.
2. Find *Try it* and tick **One projector only**.
3. Press **Start from the demo**. If lumap asks about a show that is not saved, answer that first.

**You should see:** the Design workspace, with a grid on the canvas in the middle. The grid is a test
picture. It fills one [surface](../design/surfaces.md), called `wall-left`. A surface is a shape that
you lay over something real.

**If you do not:** press `2`. That opens Design from any workspace.

## Light the projector

1. At the top of the window, click `Output: Off`. A small panel opens.
2. Press **Turn the wall on**.
3. Press **Close** in the panel.
4. Press `I`. The projector shows its name, `left`, for three seconds.

**You should see:** the grid on your wall, and `LIVE:` with the name of a display where `Output: Off`
was. The right side of the picture is softer than the left. The demo keeps that side soft for a second
projector.

**If you do not:**

- It says `PREVIEW WINDOW`. lumap found no second display. Press the Windows key and `P` together,
  and choose Extend. Then click `PREVIEW WINDOW` and press **Rescan displays**: the picture moves to the
  projector. If it does not, press **Turn the wall off**, then **Turn the wall on**.
- The grid is on the wrong screen. Click `LIVE:` and press "Show left here" beside the projector's
  display. Here "left" is the projector's name.
- It says `LIVE:` and the wall is dark. Check the projector's lens cap and its Source button, then see
  [Nothing on the wall](../reference/troubleshooting.md#nothing-on-the-wall).

## Fit the corners

1. In the middle of the window, click the grid. Its four corners get handles.
2. Drag one corner. The same corner moves on the wall.
3. Drag each corner to where you want the picture to end: the edge of the wall, a door or a picture
   frame.
4. For small steps, keep the pointer on the grid and press `Tab` until the corner you want is chosen, then press the arrow keys.

**You should see:** the grid fill the shape you chose on your wall.

**If you do not:** press `Ctrl+Z` to take back the last change. If nothing moves on the wall, look at
the top of the window again: it has to say `LIVE:`.

## Choose a look

1. On the left, press **Library**.
2. Read the line that starts *Apply to:*. It should name `wall-left`.
3. Under *Best looks*, press the picture called **Northern lights**.

**You should see:** the grid go, and slow coloured light in the same shape.

**If you do not:**

- Not under *Best looks*? Type its name in the search box.
- The wrong thing changed? Press **Take off the last library choice**, click the grid on the canvas and
  try again.

## Store three cues

A [cue](../perform/cues.md) remembers how the wall is now, so that you can come back to it. It remembers
how strong each surface is, and not which look is on it. So these three cues are full, dim and dark.

1. Press `5`. Perform opens.
2. On the left, press **+ Save current room as moment**. A card called "Moment 1" appears. A moment is a
   cue that fades in over one second.
3. Press `2` to go back to Design.
4. On the right, press **Transform**.
5. Drag *Opacity* to about 30%. The wall gets dim.
6. Press `5`, then **+ Save current room as moment** again. That is "Moment 2".
7. Press `2` and drag *Opacity* to 0%. The wall is dark.
8. Press `5`, then **+ Save current room as moment** once more. That is "Moment 3".

**You should see:** three cards on the left, and a dark wall.

**If you do not:**

- No **Transform** on the right in Design? Click the picture on the canvas first.
- No cards? Press **Storyboard** at the top of the left side.

## Fade between them

1. Stay in Perform and press [GO](../perform/cues.md), the big button at the top. It fades to the next
   cue, which is the first one now.
2. When the fade is done, press `Space`. That key is GO too.
3. Press `Space` once more. That was the last cue, and GO stops there.
4. Press **Play** on the first card to go back to the start.

**You should see:** the look come up, go dim, go dark, and come back. The card that is on the wall says
*live*.

**If you do not:** `Space` is GO only in Perform. Press `5` and try again.

## Save it

1. Press `Ctrl+S`.
2. Choose a folder and a name.

**You should see:** the file's name in the message lumap shows.

## Go live

Show mode locks the editor, so that a stray click cannot change the wall.

1. Press `F10`. A list of checks opens. Each line that is not ready has a button beside it or says what
   to do.
2. Press `F10` again. You are live.
3. Press `Space`. The wall fades to the dim cue.
4. Press `B`. The wall goes black at once. Press `B` again and the picture is back.
5. Press `Space` again. The wall fades to dark, your last cue.
6. Press `Escape` twice, quickly. The editor is unlocked.
7. To turn the projector's picture off, press `Ctrl+Shift+D`.

**You should see:** *LIVE LOCK* at the top while you are live, and your normal window after `Escape`.

**If you do not:**

- A line says *left has no display yet*. Press **Place on free displays**. With no projector, go on: the
  show opens in a small window that you can move.
- The wall stays dark after `Space`. You were on the last cue already. Unlock the editor, press **Play** on
  the first card and go live again.
- Any other line: [The go-live check](../reference/troubleshooting.md#the-go-live-check) explains it.

## What you made

A show with one surface that fits your wall, one look and three cues. Open it again from
**Menu > Recent shows**.

Where to go next:

- [Scan the room](../rig/scan.md) with a camera, so that lumap finds the things on your wall.
- Add songs, and let the [show maker](../perform/show-maker.md) build the cues to them.
- Run it from your phone with the [phone remote](../interactive/phone-remote.md).
- Leave something quiet on the wall between shows with [Ambient](../ambient/room-switch.md).
