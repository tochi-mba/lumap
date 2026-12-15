# Workspaces and Perform

Where things are in the editor: the top bar, the workspaces it switches between, the panels each
one holds, and **Perform**, the console you run the show from and keep when it goes live.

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
  *Save*, *Save as…*, *Room mappings*, *Add media…*, *Settings…*, *Lumap Co-Pilot*, *Command
  palette…*, *Hide coach bar* / *Show coach bar*, *Keyboard shortcuts* and *Check for updates*.
- **Go live**: opens the check before going live (see [Going live](#going-live)). `F10` does the
  same.
- The **output pill**: `Output: Off`, `PREVIEW WINDOW` (projector windows open but not
  full screen on a display), `LIVE: Disp 2`, `HOLDING WALL`, `DISCONNECTED` (a projector's display
  is unplugged) or `BLACKOUT`. Click it for *Output & Wall Routing*: *Show on wall* / *Close
  projectors*, *Rescan displays*, *Identify (1, 2, 3)*, *Test Card*, *Hold Wall* / *Resume Live*,
  *Push to Wall (Fade)* (greyed out until you hold the wall), *Blackout wall*, *Open Wall Sim*,
  the list of displays to put a projector on, and *Open Stage view*.
- **Wall Sim**: the simulated wall (`Ctrl+Shift+M`), see [Wall Sim](#wall-sim).
- **Studio** and **Starter**: how much of each panel opens by itself, see
  [Starter and Studio](#starter-and-studio).
- Then, only when the window is wide enough: **Co-Pilot**, **Blackout** (`B`), **Push to wall**
  (while the wall is held), **Identify** (`I`), **Undo** and **Redo**, **Ctrl+K**, and the
  **Master** fader and **Ambient sound** switch (when an ambient piece has a sound). Perform has
  no Master here: it is on the console under the bar. *Undo* says *Nothing to undo yet.* on
  hover when it is greyed out.

As the window narrows these last items go, the last-listed first. The command palette, Settings
and the Co-Pilot stay in **Menu**; Undo (`Ctrl+Z`), Redo (`Ctrl+Y`) and Blackout (`B`) keep
their keys.

Under the bar is the **coach bar**: *Rig guide*, *Design guide* and so on, one sentence on what to
do next and one button to do it (*Add projector* or *One projector per display* in Rig, *Add your
first surface* or *Add your media…* in Design, *Open Design* and so on once a workspace is done).
The *×* hides it; *Menu > Show coach bar* brings it back.

Above the canvas, in every workspace, one line says **what is on the wall and why**: *On the wall:
cue Opening, on 3 surfaces.*, *The wall is black. Blackout is on.*, *Nothing is on the wall. No
projector window is open.* Beside it are the buttons that change it: *Exit blackout*, *Turn up
Master*, *Take the pattern off*, *Hide ambient*, *Stop game mode*, or *Push to wall* and *Resume live*
while the wall is held. When several things are in the way it names the first and says how many more
there are. A live show has the same line under **LIVE LOCK**, and the phone remote at the top of its
page. If you are editing and the wall does not change, look here first.

## The workspaces

Every workspace has a left rail, the canvas in the middle and a right rail. Both rails can be
dragged wider.

### Rig

Projectors and the camera. The left rail lists **Projectors** (*+ projector*, one card per
projector, *One projector per display* when more than one display is plugged in) and the
**Camera** card. A projector card says *window open* while its window is open and *off in show*
when it will not light up in show mode. Click a card to set the projector up in the right rail;
with none selected the right rail offers *Add projector*, *Suggest blends* and, once two
projectors are scanned, *Use measured blends*. Scans, blends and calibration are in sections 1, 4
and 8 of [the manual](manual.md).

### Design

Surfaces and what they show. The left rail has two tabs:

- **Surfaces**: the **Layers** list (also Perform's *Layers* tab). It shows only the projector
  on the canvas (*On P1, top first*): switch the canvas to see another projector's surfaces. It
  has *+ surface* and *+ group*; each row has an eye (*Show or hide*) and a lock (*Lock or unlock
  (L)*), and dragging rows changes the drawing order. A scanned projector with no surfaces offers
  *Use whole scanned wall*. Under it, *Saved room spots* folds open to save, export and import a
  mapping.
- **Library**: the asset browser. The line at the top says where a click goes (*Apply to: S1*,
  or *Apply to: All on P1* with no surface selected). Search it, or filter by *All*, *Looks*,
  *Widgets*, *Room FX*, *Creatures & 3D*, *Project Media* and *Patterns & Solids*. *+ Add* makes
  new content; *Add media…* and *Add frame folder…* are under *In this show*. Right-click a tile
  for more (manual section 2, "Library right-click").

The right rail is the inspector. Select a surface and it shows three tabs: **Content**,
**Transform** and **Masks & Pins**. Select a projector and it shows that projector. With nothing
selected it says *Select a surface* and offers *Add surface* (or, on the Library tab, *Click any
tile to apply*).

### Ambient

What the room shows between shows. The left rail (*Between shows*) holds the **Ambient scene**
card; the right rail (*Automations & Room Lamp*) holds **Automations** and **Room Lamp**. See
[Ambient](ambient.md) and [Automations](automations.md).

### Interactive

Games and things that answer people. The left rail (*Interactive mode*) holds the **Game Mode**
card (Room Breaker, and *For game developers* for Spout games); the right rail (*Wall Residents*)
holds **Creatures** and **AI Companion** ([the Companion guide](companion.md)).

### Ambient, Interactive and Perform keep their right rail

In these three workspaces a click on the canvas does not swap the right rail for an inspector. A
line appears above it instead, *Selected: Surface S1*, with *Edit in Design* and *Clear*. To
change a surface's corners or content, go to Design. One exception: an ambient piece's settings
button in Ambient shows that piece's settings, with *Back to Ambient* to return.

## Command palette

`Ctrl+K`, the *Ctrl+K* button, or *Menu > Command palette…* opens it. Type part of a name: it finds
workspaces, the Design tabs (*Surfaces & layers*, *Content library*), panels (*Music &
Soundtrack*, *Room Lamp*, *Keyboard & Phone Remote & OSC & MIDI & Camera*, *Switch Starter /
Studio mode* ...), canvas overlays, actions (*Go live (Show Mode)*, *Toggle Blackout*, *Save
show*, the Wall Sim views, ambient presets, room effects), every surface (*Select surface S1*),
every cue (*GO cue ...*) and every saved room spot. Arrow keys move, `Enter` runs, `Esc` closes.

A greyed-out line says why on the right: *Add a projector first*, *Add a surface first*, *Select a
surface first*, *Engage Hold Wall first*, *Scan a projector first*. Picking a cue opens Perform
and GOes that cue; picking a surface opens Design. The palette does not open while the
show is live.

## Wall Sim

**Wall Sim** in the top bar (or `Ctrl+Shift+M`) opens *Simulated Wall*: a small window over the
editor showing the show on the photo of your scanned room, so you can rehearse with no projector
plugged in. When a scanned show is open and a projector's display is missing, a *Projector
unplugged* bar above the canvas offers *Open Wall Sim* (or *Dismiss*).

In the window: *Simulated* (the room photo with the projection on it), *Raw* (only what the
projector sends, on black) and *Wipe* (bare wall on one side, projection on the other: drag to
move the divider). *Dark* to *Light* sets the room light, *Scan* uses the light measured in the
scan. The view picker follows the canvas, or shows *All Projectors (Main Camera)*, an audience
seat or one projector. *Blur and shadows* and *Controller glow* switch those effects; *Options*
has the rest. *Pop out* makes it a window of its own, *Dock* puts it back, *Min* folds it,
*Close* closes it. While the wall is held it says *HELD*.

Wall Sim stays available in show mode, from the lock bar.

## Starter and Studio

**Starter** (the default) and **Studio** are remembered between runs. Neither hides a workspace
or a card. Studio opens a few sections that Starter leaves folded: *OSC addresses* in Perform's
*Control* tab, a projector's *Precise* and *Colour & white balance*, and Game Mode's *For game
developers*. You can still open any of them by hand in Starter. Studio also shows the MIDI learn
chip and the raw OSC addresses beside a video's or generator's speed; in Starter the address is in
the slider's tooltip. In a narrow window the two buttons become one that switches between them.

## Perform

Perform is the console. Its layout:

- Across the top, the **safety bus**: **GO** (`Space`, which only does GO in Perform or a live
  show), **Back**, **Stop all**, *Next: 3 · Finale* (what GO fades to), the running clock with
  pause and position when the list runs itself, *From the top*, and the fade bar. On the line
  under it: **Panic blackout** (*Lift blackout* while on), **Master**, **Music level**, the VU
  meter and the **GO guard**. Then a small monitor of every projector that is on, and health
  pills: *Camera* (when the show has one), *MIDI*, *OSC*, *Remote*, *Sound* (when the show has
  songs) and *Power* (when power saving is on). Click a pill to open the *Control* tab.
- The left rail: **Cues** and **Layers**. *Cues* holds *New cue* (*Cue name*, *Fade*, *Store this
  look*), *Countdown*, the **Recording** card and the *Running order*: one card per cue, with its
  own *GO* and a *live* pill on the one that is live. Select a card to rename it, *Update cue* or
  *Delete cue*.
- The right rail: *Room ambient* (folded), then two tabs. **Show** has the **Music** card and the
  **Show playlist** card. **Control** has **Keyboard**, **Phone remote**, **Control from other
  apps (OSC)**, **Camera** and **MIDI**.

Cues, music and following on are in [section 5 of the manual](manual.md#5-cues-and-show-control);
OSC, MIDI and the phone remote are there too.

**What greys out and why.** Hover a greyed-out button to see the reason:

- *GO*: *No cue to fade to* (no cues, or the last cue is live: GO a cue's own *GO* to go back),
  or *Held by the GO guard: a doubled press does not skip a cue*. The guard holds only the big GO
  and `Space`; a cue card's own *GO* and *Back* always work.
- *Back*: *There is no cue before this one*.
- *Stop all*: *Nothing is running*. It stops the fade, the cues following on, the countdown and
  the music; the look stays, and GO carries on with the next cue.

**The countdown.** Tick *Countdown* on the Cues tab, set how long it is *lasting* and what it is
*saying* (*Show starting* if left empty). The first GO then counts down on the projectors
instead of fading: GO reads *GO NOW (8 s)*, a pill shows the message and the seconds left, and
*Cancel countdown* stops it. Pressing *GO NOW* skips the rest of the countdown.

## Going live

**Go live** (or `F10`) opens *Before you go live*: one line per thing the show needs, each ticked
or with a button that fixes it, some of which take you to the workspace where the fix is. When all
are ticked the button is *Go live now*; otherwise it is *Go live anyway* (the lines are advice).
*Not yet* closes it. With the check open, `F10` again goes live. What it checks is in
[section 6 of the manual](manual.md#6-show-mode).

Going live opens every projector that is on in the show and turns Perform into the live console,
under a **LIVE LOCK** bar with the show's name (and *Eco* or *Pad low* when power saving is on).

What stays live:

- the safety bus: GO, Back, Stop all, the countdown, Panic blackout, Master and Music level;
- the cue list on the left: each cue's *GO* works, but *Locked while live: GO a cue here.
  Storing and editing wait for the unlock.*;
- the right-hand console: *Ambient & sound* with *Ambient level*, the *Playlist* of songs (read
  only), the *Setlist*, and *Phone remote* (its address, PIN and QR code, or *Start remote*);
- **Record show** (`R`, twice to stop) and **Wall Sim** on the lock bar;
- the keys `Space`, `B`, `A`, `M`, `R`, `?` and `Ctrl+S`.

What is locked: everything else. The *GO guard* says *Locked while the show is live*, the health
pills are no longer buttons, the Layers tab, the Show and Control tabs and the workspaces are
gone, and `Ctrl+K`, `F10`, the number keys, Undo, Open, New and Save as do nothing. The middle
of the screen shows every projector's picture, large; if none is on it says *No projector is on*.

**Unlock editor**: press `Escape` twice within two seconds (the bar says *Press Escape again
within 2s to unlock the editor* after the first), or tap *Unlock editor* and then *Tap again to
unlock editor*. The projectors stay open and the show keeps playing; you are back in the
workspace you went live from.
