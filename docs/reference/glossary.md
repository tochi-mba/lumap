---
updated: 2026-12-15
related: [../get-started/window.md]
---
# Glossary

What each word in the app and in these docs means.

The words lumap's pages use, one meaning each. Where the app, the project file or an OSC address
uses another word for the same thing, it is given after "also". How to write with these words is
in [How to write a lumap docs page](../STYLE.md).

## The rig

### projector

One window of lumap that fills one projector. Also "output", in OSC addresses
(`/output/<id>/...`) and the project file (`[[outputs]]`). Set up in Rig.
See [Outputs and projectors](../rig/projectors.md).

### display

A screen or projector as the computer sees it (Display 1, Display 2). A projector is placed on
a display; **One projector per display** makes one for each. See [Workspaces](../get-started/window.md#rig).

### workspace

One of the five parts of the editor, switched in the top bar or with `1`-`5`: Rig, Design,
Ambient, Interactive and Perform. See [Workspaces and Perform](../get-started/window.md).

### Rig

The workspace for projectors and the camera: placing projectors, scans, blends and calibration.

### Design

The workspace for surfaces and what they show: the **Surfaces** list, the **Library** and the
surface inspector.

### Ambient

The workspace for what the room shows between shows: the ambient scene, automations and the
room lamp. See [Ambient](../ambient/room-switch.md).

### Interactive

The workspace for games and things that answer people: Game Mode, creatures and the AI
Companion.

### Perform

The workspace you run the show from: cues, GO, music and the controllers. It stays on screen,
locked, in show mode. See [Perform](../perform/console.md#perform).

### Starter and Studio

The two interface modes, switched in the top bar and remembered between runs. Neither hides
a workspace or a card: Studio opens a few advanced sections by itself (OSC addresses, a
projector's precise and colour settings, the game developer tools) that Starter leaves folded.
See [Starter and Studio](../get-started/window.md#starter-and-studio).

### Stage view

The canvas showing every placed projector where it sits on the desktop (`T`). See
[Keyboard](shortcuts.md).

### Wall Sim

A small window showing the show on the photo of your scanned room, so you can rehearse with
no projector plugged in (`Ctrl+Shift+M`). See [Wall Sim](../get-started/wall-sim.md).

## Surfaces and masks

### surface

One shape on a projector that shows content. You drag its corners (or points) onto the real
wall. See [Surfaces and warps](../design/surfaces.md).

### warp

How a surface bends the content to fit the wall: a corner pin or a Bezier mesh.

### corner pin

A warp with four corners. The content is stretched in true perspective (a homography), so a
rectangle on a slanted wall still looks like a rectangle from the front.

### Bezier mesh

A warp with a grid of curved control points, for a surface that is round or bent (a column, a
curved screen).

### mask

A shape on a surface that hides part of it. Every mask is a cut-out or a window. Masks are on
the surface's **Masks & Pins** tab.

### cut-out

A mask that hides what is inside it, for a door or a picture frame on the wall.

### window

A mask that shows only what is inside it.

### feather

How soft a mask's edge is, in percent. 0 is a hard edge.

### pin

A named spot of the real wall (a light switch, a frame corner) marked on a surface, so content
can be aimed at it. See [Camera vision](../rig/camera.md).

## Content

### content

What a surface shows: a look, a picture, a film, a widget, the camera, a game. Also "source",
in the project file (`[[sources]]`) and OSC addresses (`/source/<id>/...`). See
[Sources](../design/media.md).

### Library

Design's tab of everything you can put on a surface, filtered by *Looks*, *Widgets*, *Room FX*,
*Creatures & 3D*, *Project Media* and *Patterns & Solids*. Click a tile to put it on the
selected surface.

### look

A ready-made animated picture that needs no files, chosen from the Library or with
`lumap new --look`. `lumap looks` lists them.

### generator

The kind of content a look is made from: a pattern drawn by lumap, with a speed and a tint.
Looks are grouped by what their generator draws (scenes, illusions, edges and more).

### widget

Live information drawn on the wall: a clock face, the weather, an agenda, the computer's
status. See [Widgets, clocks and looks](../design/widgets.md).

### room effect

Content that reads the scanned room, such as snow that settles on the ledges the scan found.
It covers the whole wall. See [Room effects](../design/room-effects.md).

### test pattern

A still picture for lining projectors up: grid, crosshair, colour bars, grey steps, blend
check. It does not show in show mode.

## Blending

### edge blending

Where two projectors overlap, each fades out across the overlap so the seam disappears. lumap
fades in linear light, the way light adds up on the wall. See
[Blending](../rig/edge-blending.md).

### blend gamma

A number that matches the fade to how a projector turns numbers into light, so the overlap is
as bright as the rest. `Alt+[` and `Alt+]` change it for the shown projector.

## The camera and the room

### scan

Calibrating projectors through the camera: each projector shows stripes, the camera
photographs them, and lumap learns where every projector pixel lands in the room. Started with
**Scan the room** on Rig's **Camera** card. See [The camera](../rig/camera.md).

### careful scan

A slower scan that photographs each stripe slowly and reads fainter ones, for a room in
daylight (**Scan carefully (slower, for daylight)**).

### Whole room

A choice of Design's view that shows every scanned projector's surfaces over the camera's
photo of the room.

### room view

Content that spans every scanned projector as one picture of the room, so a look runs on
across projectors. Made with **Design on the room** in the Library. Also `room_view` in the
project file.

### focus map

A canvas overlay that shows where each projector is sharp and where it is soft, from the scan
(**Focus map**). Text and thin lines belong where it is sharp.

### room spot

A saved room calibration (projector placement and scans) that you can bring back, export and
import (**Saved room spots** under the Surfaces list). Also "mapping", in
`lumap export-mapping` and the `.lumap-map.toml` file.

## Running the show

### cue

A stored state of the whole show (every surface's level, the master, the room lamp). **Store
this look** makes one. See [Cues and show control](../perform/cues.md).

### fade

The seconds a cue takes to arrive from the one before.

### GO

The button (and `Space`) that fades to the next cue.

### follow-on

A cue that starts by itself when the one before has finished, so the cue list runs itself.
See [A list that runs itself](../perform/self-running-list.md).

### GO guard

The seconds after a GO during which another GO is ignored, so a doubled press does not skip a
cue.

### master

One fader over the brightness of the whole show (`/show/master`).

### blackout

Everything dark at once (`B`, `/show/blackout`), until it is lifted.

### show mode

The locked state you run a show in: every projector open, editing locked, the controllers
live. **Go live** (`F10`) enters it after a check; pressing `Escape` twice leaves it. See
[Show mode](../perform/go-live.md).

### LIVE LOCK

The bar across the top of the screen in show mode, with the show's name, **Record show** and
**Wall Sim**.

### setlist

A saved list of shows that play one after another, from the **Show playlist** card in
Perform. Saved as a `.lumap-setlist.toml` file.

## Between shows

### ambient scene

What the room shows when no show runs: pieces on the mapped surfaces, a sound, the room lamp.
See [Ambient](../ambient/room-switch.md).

### piece

One thing in the ambient scene, sitting on one surface (a clock, a look, a widget).

### day part

A time of day an ambient piece shows in: dawn, morning, midday, afternoon, golden hour, dusk,
evening, night, or all day.

### automation

A "when this, then that" rule, such as a doorbell notification showing a banner. Set up in the
Ambient workspace. See [Automations](../ambient/automations.md).

### presence

lumap watching the camera for movement, to wake or dim the ambient scene when people come and
go. See [Presence](../ambient/presence.md).

### zone

An area of the camera's picture that lumap watches for movement; it can press a cue or move a
fader. See [Camera vision](../interactive/zones-and-gestures.md#zones-and-gestures).

### companion

The AI Companion: a character on the wall that an AI or a script moves and speaks through. See
[the Companion guide](../developers/companion.md).

### SafeMap

The AI Companion's map of where on the wall it can be read: sharp, lit, uncluttered places,
away from the zones you blocked.

## Control and connections

### phone remote

The web page a phone opens from the QR code in Perform's **Control** tab, with five tabs
(*Show*, *Room*, *Companion*, *Game*, *Ask*). Each link is for one role (a show operator, the
room, a guest or a game pad) and can do only what that role may. See
[Phone remote](../interactive/phone-remote.md).

### OSC

Open Sound Control, the network messages show control software (QLab, TouchOSC, Companion)
sends. lumap listens on a port (9000 by default) for addresses such as `/cue/go`. See
[OSC](../perform/control.md#osc).

### OSC feedback

lumap sending every change back to a control surface, so its faders follow the show.

### MIDI learn

Linking a fader or button on a MIDI controller to a control in lumap by moving it. See
[MIDI learn](../perform/control.md#midi-learn).

### Spout

A Windows way for programs to share pictures on the graphics card. lumap shows a Spout
sender (a game, TouchDesigner) on a surface.

### Stage Kit

The files lumap exports for a game developer: `stage.json` (every surface's place and role)
and `stage_template.png`. See [The Complete Game Kit](../developers/game-kit.md).

### the lab

A local automation interface (`lumap --lab`) for driving lumap from scripts on real hardware.
See [the lab](../developers/lab.md).

### `.lumap.toml`

The show file: one plain-text file holding projectors, surfaces, content, cues and settings.
`lumap validate` checks it.
