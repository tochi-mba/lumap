---
updated: 2026-12-22
related: [first-light.md, top-bar.md, ../rig/projectors.md, ../design/surfaces.md, ../perform/console.md]
---
# The window

The welcome screen, the five workspaces, and what each side of the window is for.

## The welcome screen

**New here?** Press **Light up my wall**. It is the guided way to a first show, one question a page,
and [Light up your wall](first-light.md) says what each page asks.
[Your first show](first-show.md) comes after it, and makes one show by hand. On a computer that has no shows yet
it is the first card. Once you have shows it is a plain row under *Set up my room*.

Below it the welcome screen offers three paths: **Try it** (*Start from the demo*, or tick
*One projector only*; with no projector plugged in, the *Practice wall* opens and shows it there), **Set up my room**
(projector, scan, effect, with a row that shows which steps the open show has done, and what
each action needs beside it) and **Open a show**. It lists the displays it found once, with
one *Rescan displays*.

At the top is **Party now**: people are at the door, and the mapped room dances to your songs or to
what is playing on this computer. See [A party right now](../perform/party.md).

## The workspaces

Every workspace has a left rail, the canvas in the middle and a right rail. Both rails can be
dragged wider.

### Rig

Projectors and the camera. The left rail lists **Projectors** (*Add a projector*, one card per
projector, *Use every display* when more than one display is plugged in) and the
**Camera** card. A projector card says *window open* while its window is open and *off in show*
when it will not light up in show mode. Click a card to set the projector up in the right rail;
with none selected the right rail offers *Add projector*, *Suggest blends* and, once two
projectors are scanned, *Use measured blends*. More: [Projectors and displays](../rig/projectors.md),
[Edge blending](../rig/edge-blending.md) and [Scan the room](../rig/scan.md).

### Design

Surfaces and what they show. The left rail has two tabs:

- **Surfaces**: the **Layers** list (also Perform's *Layers* tab). It shows only the projector
  on the canvas (*On P1, top first*): switch the canvas to see another projector's surfaces. It
  has *+ surface* and *+ group*; each row has an eye (shown or hidden) and a lock (`L`), and dragging rows changes the drawing order. A scanned projector with no surfaces offers
  *Use whole scanned wall*. Under it, *Saved room spots* folds open to save, export and import a
  mapping.
- **Library**: the asset browser. The line at the top says where a click goes (*Apply to: S1*,
  or *Apply to: All on P1* with no surface selected). Search it, or filter by *All*, *Looks*,
  *Widgets*, *Room FX*, *Creatures & 3D*, *Project Media* and *Patterns & Solids*. *+ Add* makes
  new content; *Add media…* and *Add frame folder…* are under *In this show*. Right-click a tile
  for more ([The content library](../design/library.md)).

The right rail is the inspector. Select a surface and it shows three tabs: **Content**,
**Transform** and **Masks & Pins**. Select a projector and it shows that projector. With nothing
selected it says *Select a surface* and offers *Add surface* (or, on the Library tab, *Click any
tile to apply*).

### Ambient

What the room shows between shows. The left rail (*Between shows*) holds the **Ambient scene**
card; the right rail (*Automations & Room Lamp*) holds **Automations** and **Room Lamp**. See
[Ambient](../ambient/room-switch.md) and [Automations](../ambient/automations.md).

### Interactive

Games and things that answer people. The left rail (*Interactive mode*) holds the **Game Mode**
card (Room Breaker, and *For game developers* for Spout games); the right rail (*Wall Residents*)
holds **Creatures** and **AI Companion** ([the Companion guide](../developers/companion.md)).

### Ambient, Interactive and Perform keep their right rail

In these three workspaces a click on the canvas does not swap the right rail for an inspector. A
line appears above it instead, *Selected: Surface S1*, with *Edit in Design* and *Clear*. To
change a surface's corners or content, go to Design. One exception: an ambient piece's settings
button in Ambient shows that piece's settings, with *Back to Ambient* to return.

## Switches, cards and messages

- A **switch** has a small box before its words, ticked while it is on. Press it again to turn it
  off: it stays in the same place and keeps its name. One of several choices has a ring instead,
  with a dot in the one that is picked.
- A **card** opens and folds from its whole title.
- **News** (*Saved*, *Undid*) goes by itself after a few seconds. What **could not be done**
  stays, in red and with what to do about it, until you press **Dismiss**.

## A control that is greyed out

A control you cannot use yet stays where it is, greyed out, and says why when the pointer rests on
it. Where lumap can do what is missing, the reason stands under it with a button:

| The button | What it does |
|---|---|
| **Scan this projector**, **Scan the room** | Starts the scan with your camera. With no camera, it opens the *Calibration Studio*, which says what is missing |
| **Add a projector** | Adds one and leaves you where you are. Pick its display in Rig later |
| **Add a surface** | Adds one as large as the projector's picture and leaves you where you are. Fit its corners in Design later |
| **Unlock this surface**, **Copy the selected surface**, **Select the surface** | Does that one thing from the canvas's menus, and then offers what you were after |
| **End blackout** | Brings the picture back on every projector |
| **Turn on Speak aloud**, **Turn on Vibration**, **Avoid blurry zones** and others like them | Ticks the box the control waits for, in place |

lumap remembers what you were about to do. When the scan is done or the projector is there, one
line says so and offers it, for example *The scan is done.* with **Check on the wall**. A press
takes you back to where you were and does it. Nothing happens by itself: **Not now** puts the line
away, and so does calling the scan off. The buttons work with the keyboard and by touch. While a
show runs, none of them changes it: they are not there, or are greyed out and say so.

## Starter and Studio

**Starter** (the default) and **Studio** are remembered between runs. Neither hides a workspace
or a card. Studio opens a few sections that Starter leaves folded: *OSC addresses* in Perform's
*Control* tab, a projector's *Precise* and *Colour & white balance*, and Game Mode's *For game
developers*. You can still open any of them by hand in Starter. Studio also shows the MIDI learn
chip and the raw OSC addresses beside a video's or generator's speed; in Starter the address is in
the slider's tooltip. In a narrow window the two buttons become one that switches between them.

## Settings -> Live shows

Under **Settings -> Live shows**, toggle **Allow closing while a show is running** (*When off, lumap asks before closing during a live show.*). With it off (the default), closing the window during a live show opens an **A show is running** prompt offering **Stop show & close**, **Keep running**, and **Don't ask again while a show is running**; pressing close a second time within three seconds still exits right away. With it on, closing skips the show-running prompt and goes straight to the unsaved-changes check if needed.

## Settings -> Speakers

Under **Settings -> Speakers**, lumap detects your Windows audio endpoint topology (`Mono`,
`Stereo`, `4.0`, `5.1`, or `7.1` surround) and shows an honest notice of what speaker placement your
hardware actually supports. Use **"Find my speakers"** to send three gentle calibrated knocks to
each speaker on the top-down room diagram, swap Front/Rear or L/R channels if cables are backwards,
confirm with a round-the-room chime check, and toggle **Spread stereo songs to surround** (*Songs all
round*). Profiles save automatically per computer and audio device configuration.

## Built-in help

These open the guide at the right page:

- the `?` button at the top of each workspace, and the `?` on some of the cards;
- the `?` beside a line of the check before going live that is not ticked and has a button;
- **Help for this**, when you right-click a slider that the guide explains;
- **Menu > Help**, which has the page for the workspace you are in, *Documentation*, *Troubleshooting* and
  *Show keyboard shortcuts*.

`F1` and `?` open the list of keyboard shortcuts, and close it again. They do not open the guide. While
you [light up your wall](first-light.md) they open the tips for the page you are on. While you type
in a text field they open nothing.

- **Offline or online.** When no projector window is open, lumap opens the bundled local HTML manual beside the app (falling back to the online guide).
- **Projector-safe.** Whenever any projector window is open, lumap never launches a browser window over the wall. It shows the page's address in its own window instead, with **Copy link** and a QR code for your phone. In show mode the help links are greyed out, so nothing can open over the show.
