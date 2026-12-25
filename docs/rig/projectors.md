---
updated: 2026-12-22
related: [stage-view.md, edge-blending.md, colour.md, ../design/corner-pin.md, ../ambient/after-a-restart.md]
---
# Projectors and displays

Tell lumap which projector is plugged into which display, so that the show opens on the wall and not on
your laptop.

**Before you start:**

- Plug the projector in, switch it on, and pick the input this computer is on.
- On Windows, set the displays to Extend (`Win+P`).

## Put a projector on its display

1. Open **Rig**. The projectors are listed on the left, under the scan card.
2. Press **Use every display** to have a projector on each display but the one lumap is on. The
   button is there when the computer has more than one display. For a single one, press
   **Add a projector**.
3. Click the projector's card. Its settings open on the right.
4. Under **Placement**, choose its display. **Look for displays again** finds one you have just
   switched on.
5. Press **Turn this projector on**.
6. Press **Flash the names**, or `I`.

**You should see:** the projector's name on the wall for three seconds, and "window open" on its card.
Leave **On in show mode** switched on for each projector that takes part in the show.

**Tip:** the quickest start is **Light up my wall** on the welcome page. It puts a warm light on the
projector and asks whether your wall glows. See [Light up your wall](../get-started/first-light.md).
**Create 1 projector**, on the same page, starts a new show with one projector on its display. With more
displays the button names how many it makes.

A projector that is on a display fills it, without a frame, and stays on top. One that is not on a
display opens as a small window you can drag about.

**If it goes wrong:**

- The right rail says that the projector is on your only screen or on your main screen: choose another
  display. `Ctrl+Shift+D` closes every projector window.
- Two projectors have changed places: press **Flash the names**, then choose each one's display again.
- [Nothing on the wall](../reference/troubleshooting.md#nothing-on-the-wall)
- [The wall shows the Windows desktop](../reference/troubleshooting.md#the-wall-shows-the-windows-desktop)

## Bring last night's projectors back

Press **Put last night's show back on the wall** on the welcome page. Each projector opens on the
display it was on last night. One that is switched off waits for its own display and starts when you
turn it on. It never opens on another screen. See
[The next evening](../ambient/after-a-restart.md#the-next-evening).

## Type a size or a place

**Studio only:** the **Precise** section is open by itself in Studio, and folded in Starter.

Under **Precise** you type the projector's width and height in pixels. A projector that is not on a display
also has **Use current window position**: drag its window where you want it, then press this to keep it
there.

## A projector keeps its own display

The number of a display can change. *Display 2* may be your laptop tomorrow, when something was plugged
in or taken away. On Windows, lumap goes by the projector itself and not by its number. It learns which
one it is while the projector is on, and keeps that with the show the next time you save it. The
[platforms page](../reference/platforms.md) says which computers can do this. Elsewhere lumap goes by
the display's name, place and size.

When a projector is off, its window waits. It does not open on your laptop's own screen, on the display
the editor is on, or on a virtual display, unless you choose that display yourself.

When lumap is not sure, it asks on the line above the canvas, and on the live bar during a show:

| What happened | What lumap does | What you can press |
| --- | --- | --- |
| The projector is not there, and another display is free | Waits | Put it on the free display, or **Leave it** |
| The same projector is on another connection | Uses it | **It is right**, or move it to a free display |
| Another projector stands in its place | Uses it | **It is right**, or move it to a free display |
| Two projectors look the same and both changed connection | Uses the nearest | Swap them, or **They are right** |
| The display has another shape, such as 4:3 for 16:9 | Keeps the picture's shape between black bars | **Use the whole display** and scan the room again, or **Leave it** |

A press that would move a picture waits until the show is stopped. Putting a dark projector on a free
display always works.

<details>
<summary>How it works</summary>

The show's file holds only a code made from the projector's details, never its serial number.

A display that comes back smaller or larger in the same shape needs nothing: the picture still fits, and
lumap says so.

</details>

## Right-click menus in Rig

Almost everything here is also on the cards and in the right rail. Right-click is only the short way.

| Right-click | What the menu has |
| --- | --- |
| A projector's card | A box for a new name with **Rename it**, **Open its window** or **Close its window**, **Identify this projector**, **Put on a display**, **Scan it with the camera**, **Suggest blends from overlaps**, **Lights up in show mode**, **Test pattern on it**, **Did it move?**, **Check it for glare**, **Delete this projector** |
| A projector in Stage view | **Open its window** or **Close its window**, **Identify this projector**, **Put on a display**, **Scan it with the camera**, **Suggest blends from overlaps**, **Lights up in show mode** |
| An empty place in Stage view | **+ Add a projector**, **Make one projector per display**, **Suggest blends for every projector** |
| The Camera card | **Look through the camera** or **Stop looking through it**, **Turn the picture left**, **Turn the picture right**, **Mirror the picture**, **Hold it open**, **Mark it busy for another app** or **Release it back to lumap**, **Refresh the camera list**, **Open the Calibration Studio** |
| An extra camera's row | **Use it for**, **Rename this camera**, **Remove this camera**, **Refresh the camera list**, **Open the Calibration Studio** |
| The picture of a finished scan | **Review them in Design**, **Play the room on the wall**, **Try an effect on the wall**, **Sharpen the unsure spots**, **Fix the scan with Claude**, and a tick for each layer of the picture |
| A found surface's name | **Rename this surface**, then the same as the picture |

**Did it move?** and **Check it for glare** need a scan of that projector. Pressing **Delete projector** in the confirmation prompt removes a projector and its surfaces, and Undo brings both back.
