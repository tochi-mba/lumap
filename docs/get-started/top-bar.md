---
updated: 2026-12-22
related: [window.md, ../reference/shortcuts.md]
---
# The top bar and the command palette

What every button along the top does, and how to jump to anything by typing its name.

## The top bar

The bar across the top always has the workspace tabs on the left: **Rig**, **Design**,
**Ambient**, **Interactive** and **Perform**. Press `1` to `5` (or `Ctrl+1` to `Ctrl+5`) to
open one. A tab you are not on gets a small tick when its
groundwork is done: Rig when a projector is on a display, scanned or open, Design when it has a surface and every
surface shows content, Perform when a cue is stored. Ambient and Interactive never tick. Hover a
tab and the status bar at the bottom says what it is for.

On the right, from the edge inwards:

- **Menu**: the show's name, *Home* (the welcome screen), *New show*, *New show, keep the
  projectors*, *Open…*, *Recent shows* (greyed out until you have opened or saved a show),
  *Save*, *Save as…*, *Earlier versions…* (see [Earlier versions](files.md#earlier-versions)), *Room mappings*, *Add media…*, *Paste a picture or files*,
  *Settings…*, *Lumap Co-Pilot*, *Command palette…*, *Hide coach bar* / *Show coach bar*, *Keyboard shortcuts* and *Check for updates*.
- **Go live**: opens the check before going live (see [Going live](../perform/go-live.md#in-short)). `F10` does the
  same.
- The **output pill**: `Output: Off`, `PREVIEW WINDOW` (projector windows open but not
  full screen on a display), `LIVE: Disp 2`, `HOLDING WALL`, `DISCONNECTED` (a projector's display
  is unplugged) or `BLACKOUT`. Click it for *Output & Wall Routing*: *Show on wall* / *Close
  projectors*, *Rescan displays*, *Flash the names*, *Test picture*, *Hold the wall* (press it
  again to let the wall follow you), *Send to the wall* (greyed out until you hold the wall), *Blackout*, *Simulated wall*,
  the list of displays to put a projector on, and *Open Stage view*.
- **Blackout** (*End blackout* while the wall is black, `B`).
- **Studio** and **Starter**: how much of each panel opens by itself, see
  [Starter and Studio](window.md#starter-and-studio).
- Then, only when the window is wide enough: **Co-Pilot**, **Send to the wall**
  (while the wall is held), **Identify** (`I`), **Undo** and **Redo**, **Ctrl+K**, and the
  **Master** fader and **Ambient sound** switch (when an ambient piece has a sound). Perform has
  no Master here: it is on the console under the bar. *Undo* takes back what you edited and leaves
  what was moved live since (see [Undo and what is moved live](../perform/control.md#undo-and-what-is-moved-live)). *Undo* says *Nothing to undo yet.* on
  hover when it is greyed out.

As the window narrows these last items go, the last-listed first. The command palette, Settings
and the Co-Pilot stay in **Menu**, which has *Show more tools* too once the bar has no room for it. In a window under
760 points wide the workspace tabs scroll sideways when they do not fit, so that **Menu**, **Go live**,
the output pill and **Blackout** stay whole, and the workspace's *?* is in *Menu > Help* only.
Undo (`Ctrl+Z`), Redo (`Ctrl+Y`) and Blackout (`B`) keep
their keys.

Above the canvas, **Wall Sim** opens the [simulated wall](wall-sim.md) (`Ctrl+Shift+M`).
In Design, open Layout to hide either side panel. Focus canvas hides both panels and keeps
the output controls in reach. Choose Show panels to restore the side panels. In a narrow window,
choose Show browser or Show inspector in Layout. Drag the edge of either panel to resize it.
lumap remembers those widths, and Reset layout restores their defaults.

Under the bar is the **coach bar**: *Rig guide*, *Design guide* and so on, one sentence on what to
do next and one button to do it (*Add projector* or *Use every display* in Rig, *Add your
first surface* or *Add your media…* in Design, *Open Design* and so on once a workspace is done).
The *×* hides it; *Menu > Show coach bar* brings it back.

Above the canvas, in every workspace, one line says **what is on the wall and why**: *On the wall:
cue Opening, on 3 surfaces.*, *The wall is black. Blackout is on.*,
*The wall is dark: no piece is set for this hour.*, *Nothing is on the wall. No
projector window is open.* Beside it are the buttons that change it: *End blackout*, *Turn up
Master*, *Take the pattern off*, *Take it off* (a Set up pattern), *Hide ambient*, *Stop game mode*, or *Send to the wall* and *Let it follow again* while the wall is held. **Send to the wall** replaces the held picture immediately on each enabled projector, without a fade. Further edits stay private until you push again or resume. When several things are in the way it names the first and says how
many more there are. A live show has the same line under **LIVE LOCK**, and the phone remote at the
top of its page. If you are editing and the wall does not change, look here first.

## Hold Wall

Change the show without anybody seeing you work. *Hold the wall*, in the output pill, freezes what every
projector shows. Your changes then stay on the canvas. When you like them, *Send to the wall*
puts them on the wall immediately, without a fade, and the wall stays held for the next change. *Let it follow again* ends the hold:
from then on every change shows on the wall at once. While the wall is held, the output pill says
`HOLDING WALL` and the bar above the canvas says *Wall held*. A blackout still works.

Right-click menus call it *Hold the wall*, and *Let it follow again* to end it. After a push
the status bar confirms that the new picture is held.

## Test picture

*Test picture*, in the output pill, puts an alignment grid on every projector at once, so you can
focus them and see where they reach. Choose it again to take the grid away. It never changes your
show.

## Command palette

`Ctrl+K`, the *Ctrl+K* button, or *Menu > Command palette…* opens it. Type part of a name: it finds
workspaces, the Design tabs (*Surfaces & layers*, *Content library*), panels (*Music &
Soundtrack*, *Room Lamp*, *Keyboard & Phone Remote & OSC & MIDI & Camera*, *Switch Starter /
Studio mode* ...), canvas overlays, actions (*Go live (Show Mode)*, *Blackout*, *Save
show*, the Wall Sim views, ambient presets, room effects), every surface (*Select surface S1*),
every cue (*GO cue ...*) and every saved room spot. Arrow keys move, `Enter` runs, `Esc` closes.

A greyed-out line says why on the right: *Add a surface first*, *Select a
surface first*, *Engage Hold Wall first*. Where lumap can do what is missing, the line has a
button instead, such as **Add a projector** or **Scan the room**
([A control that is greyed out](window.md#a-control-that-is-greyed-out)). Picking a cue opens Perform
and GOes that cue; picking a surface opens Design. The palette does not open while the
show is live.
