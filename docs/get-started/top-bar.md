---
updated: 2026-12-22
related: [window.md, wall-sim.md, ../reference/shortcuts.md]
---
# The top bar and the command palette

What every button along the top does, and how to jump to anything by typing its name.

## The top bar

On the left are the five workspaces: **Rig**, **Design**, **Ambient**, **Interactive** and
**Perform**. Press `1` to `5` (or `Ctrl+1` to `Ctrl+5`) to open one. Rest the pointer on a tab and
the status bar at the bottom says what it is for. The `?` after the tabs opens the guide page of the
workspace you are in.

A tab you are not on gets a small tick when its groundwork is done: Rig when a projector is on a
display, scanned or open, Design when it has a surface and every surface shows something, Perform
when a cue is stored. Ambient and Interactive never tick.

On the right, from the edge inwards:

- **Menu**: everything about the show as a whole, see [The Menu](#the-menu).
- **Go live** (`F10`): opens the check before a show
  ([Going live](../perform/go-live.md#in-short)).
- The **output pill**: says what your projectors are doing. Click it to turn the wall on or off, see
  [The output pill](#the-output-pill).
- **Send to the wall**: here only while a projector window is open and the wall is held, see
  [Hold the wall](#hold-wall).
- **Blackout** (`B`): makes every projector black. The button then says **End blackout**.
- **Camera on**: here only while lumap uses a camera. Click it to see what uses the camera and to
  turn it off; it then says *Camera off* until you turn it on again.
- **Studio** and **Starter**: how much of each panel opens by itself, see
  [Starter and Studio](window.md#starter-and-studio).

A wider window shows more: **Co-Pilot**, **Identify** (`I`, flashes each projector's name on its
wall), **Undo** and **Redo**, the *Ctrl+K* button, the **Master** fader and, when an ambient piece
has a sound, the **Ambient sound** switch. In a narrow one the Co-Pilot, Undo, Redo
and the command palette are in **Menu** too, and their keys always work. Perform has no Master here:
it is on the console under the bar.

*Undo* (`Ctrl+Z`) takes back what you edited and leaves what was moved live since (see
[Undo and what is moved live](../perform/control.md#undo-and-what-is-moved-live)).

## The Menu

| In the Menu | What it does |
|---|---|
| The box at the top | The show's name. Type to change it |
| *Home* | Back to the welcome screen |
| *Undo*, *Redo* | Take back an edit, or make it again |
| *New show*, *Light up my wall*, *New show, keep the projectors* | Start again: empty, guided one question at a time, or with the projectors you have now |
| *Open…*, *Recent shows* | Open a show you saved |
| *Save*, *Save as…* | Keep the show in its file, or in a new one |
| *Earlier versions…* | Get an older copy back ([Earlier versions](files.md#earlier-versions)) |
| *Room mappings* | Save where the projectors and surfaces are, or load that into another show |
| *Add media…*, *Paste a picture or files* | Bring in films and pictures |
| *Help* | This guide, the shortcuts, what is new, and *Save a report* or *Report a problem* |
| *Settings…* | lumap's own settings ([Settings](files.md#settings)) |
| *Lumap Co-Pilot*, *Command palette…* | Ask the AI helper, or find anything by name |
| *Hide coach bar* / *Show coach bar* | The line of advice under the top bar |
| *Check for updates* | Look for a newer lumap now |

## The output pill

| It says | It means |
|---|---|
| `Output: Off` | No projector window is open. Nothing is on the wall |
| `LIVE: Disp 2` | The show is on display 2. With more than one it says how many, `LIVE: 2 displays` |
| `PREVIEW WINDOW` | A projector window is open as a small window, not full screen on a display |
| `NOT FULL SCREEN` | A projector window does not fill its display. Close it and open it again |
| `HOLDING WALL` | The wall keeps its picture while you work, see [Hold the wall](#hold-wall) |
| `DISCONNECTED` | A projector's display is unplugged or off |
| `BLACKOUT` | Every projector is black on purpose |

Click the pill for *Output & Wall Routing*:

- **Turn the wall on** opens a full-screen window on each projector's display. **Turn the wall off**
  closes them all.
- *Rescan displays* looks for displays again, after you plug in a projector.
- *Flash the names* shows each projector's name on its wall for a moment, so you can see which is
  which.
- *Test picture* puts an alignment grid up, see [Test picture](#test-picture).
- *Hold the wall* and *Send to the wall* are explained in [Hold the wall](#hold-wall).
- *Practice wall* shows the show on a photo of your room ([Practice wall](wall-sim.md)).
- The list of displays puts a projector on the display you pick. The one with lumap's own window on
  it says *Editor*.
- *Open Stage view* shows how the projectors stand beside each other.

A right-click on the pill offers *Open all placed windows*, *Identify all* and *Stage Layout*.

## Hold Wall

Hold the wall to change the show without anybody seeing you work.

1. Click the output pill and press *Hold the wall*. The status bar says *Wall held* and
   every projector keeps the picture it has.
2. Work on the canvas. Nothing you change shows on the wall.
3. Press **Send to the wall** when you like it. The new picture goes up at once, without a fade, and
   the wall is held again for the next change.
4. Press *Let it follow again* to end the hold. From then on every change shows at once.

Meanwhile the pill says `HOLDING WALL`. **Blackout** works on a held wall too. *Send to the wall* is
greyed out while nothing is held.

## Test picture

*Test picture*, in the output pill, puts an alignment grid on every projector at once, so you can
focus them and see where they reach. Press it again to take the grid away. Do that before you save:
a grid that is on is saved with the show.

## What is on the wall

One line above the canvas, in every workspace, says what is on the wall and why. If you are editing
and the wall does not change, look here first:

- *On the wall: cue Opening, on 3 surfaces.*
- *The wall is black.* *Blackout is on.*
- *Nothing is on the wall.* *No projector window is open.*
- *The wall is dark: no piece is set for this hour.*

When something is in the way, a button beside it takes it away: *Turn up Master*, *Take the pattern
off*, *Hide ambient*, *Stop game mode*, *Send to the wall* or *Let it follow again*. When several
things are in the way it names the first and says how many more there are. **It looks wrong** is
always there: it helps you find out why the picture is not as you want it.

A live show has the same line under **LIVE LOCK**, and the phone remote has it at the top of its
page.

## Around the canvas

- **Practice wall**, above the canvas, opens the [practice wall](wall-sim.md) (`Ctrl+Shift+M`).
- *Layout*, in Design, hides either side panel. *Focus canvas* hides both and *Show panels* brings
  them back. In a narrow window it has *Show browser* and *Show inspector*. Drag the edge of a panel
  to make it wider; lumap remembers, and *Reset layout* puts it back.
- The **coach bar** (*Design guide* and so on), under the top bar, says in one sentence what to do
  next, often with a button to do it, such as *Add projector* in Rig. The *×* hides it;
  **Menu > Show coach bar** brings it back.

## Command palette

The command palette finds anything by its name. Press `Ctrl+K` or choose **Menu > Command palette…**,
type part of a name, move with the arrow keys and press `Enter`. `Esc` closes it.

It finds:

- the workspaces and panels, such as *Content library*, *Music & Soundtrack* and *Room Lamp*;
- switches, each with *on* or *off* beside it, such as *Studio tools*, *Blackout*, *Hold the wall*
  and *Practice wall*;
- actions, such as *Go live (Show Mode)*, *Save show* and *Flash the names*;
- ambient presets and room effects;
- every surface and cue in the show and every room spot you saved: type its name.

Picking a surface opens Design. Picking a cue opens Perform and plays that cue at once.

A greyed-out line says why on the right: *Add a surface first*, *Select a surface first*, *Press Hold
the wall first*. Where lumap can do what is missing, the line has a button instead, such as **Add a
projector** or **Scan the room**
([A control that is greyed out](window.md#a-control-that-is-greyed-out)). The palette does not open
while the show is live.
