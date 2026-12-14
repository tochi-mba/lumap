# lumap manual

This is the user guide. The README has the two-minute start; this page covers everything
else, in the order a show comes together.

## 1. Outputs and projectors

The welcome screen offers three paths: **Try it** (*Start from the demo*, or tick *One projector
only*; with no projector plugged in it plays in the Wall Sim preview), **Set up my room**
(projector, scan, effect, with a row that shows which steps the open show has done, and what
each action needs beside it) and **Open a show**. It lists the displays it found once, with
one *Rescan displays*.

An **output** is one projector. Create them from the welcome screen (*Create N projector(s)*
makes one per secondary display, placed and full size) or with *+ output* in the tree.

- **Placement** ties an output to a monitor. *Fill monitor …* sets size and position from the
  OS; *Use current window position* takes the preview window where you dragged it. Placed
  outputs open borderless and always on top. Unplaced ones open as draggable previews.
- **Identify** (`I`) flashes every output's id, size and a colour on its projector for three
  seconds.
- **Edit on the wall**: while not in show mode, output windows draw the same handles as the
  canvas and accept the same drags and keys, so you can calibrate while looking at the
  surface. *View → Handles on output windows* turns it off. The cursor hides after two seconds
  of stillness on an output.
- **Stage view** (`T`) draws every placed output to scale on the virtual desktop with monitor
  outlines; overlaps are highlighted and labelled with their size (*Overlap 384x1080 px*). Click
  selects, drag moves the placement. Point at a free display to see which projector a click
  puts there. Outputs that are not on a display yet wait in a dock along the bottom, which
  scrolls when there are many: drag one onto a display, or click it and then click the display.
- **Colour**: brightness, contrast and gamma per output.

## 2. Surfaces and warps

A **surface** puts a source on an output. Add one with *+ surface* (an output must be
selected or exist).

- **Corner pin**: drag the four corners. Shift-drag moves the whole surface. Arrow keys nudge
  the active handle by one output pixel; Shift ×10, Alt ×0.1. The status bar shows the active
  handle in output pixels.
- **Bezier mesh**: *Make it curved* (the two numbers beside the button set the grid: patches
  across and down), then drag the control points. *Flatten the curve* and *Back to four
  corners* are one click.
- **Canvas**: scroll to zoom, middle-drag or Ctrl-drag to pan, `0` fits. `G` toggles a grid in
  output space, `S` snapping to edges, centre and grid lines.
- **Align** menu: flip horizontal/vertical, rotate 90°, fit to output, centre, match the
  source's aspect.
- **Lock** (`L`) hides the handles so a finished surface cannot be nudged by accident.
  **Duplicate** (Ctrl+D), **Forward/Backward** change draw order, rename in the inspector,
  right-click a tree item or the canvas for the same actions. The bar beside a selected
  surface has *Lock*, *Duplicate*, *Curve*, *Delete* and *More* (flip, rotate, fit the
  projector, bring to front, send to back).
- **Right-click on the canvas**: on a surface (it becomes the selection; one already in a
  multi-selection keeps the others) the tree's menu plus *Zoom to this surface*, *Bend into a
  curve* / *Back to four corners*, *Match source aspect*, *Look closer with the camera*,
  *Check alignment on the wall* and *Copy surface*; on a corner *Reset this corner*, *Snap to
  the room edge* and *Pin this corner*; on a cut-out point *Delete this cut-out point* and
  turning the cut-out inside out; on a pin *Remove this pin*; on empty canvas *+ Add surface
  here*, *+ Pick surface here (Magic Wand)*, *Paste surface here*, the grid, snap and scan
  overlays, the views and *Fit the view*. On the stage, a projector offers its window,
  *Identify this projector*, *Put on a display*, *Scan it with the camera*, blends and *Lights
  up in show mode*; empty stage offers *+ Add a projector*, *Make one projector per display*
  and blends for every projector.
- **Masks** (the *Masks & Pins* tab): *+ cut-out* adds a feathered polygon. Switch it between
  *Cut-out* (hides what is inside) and *Window* (shows only what is inside), set *Feather* in
  percent, drag its points on the canvas, and double-click an edge to add a point. The tab
  also lists the surface's named *Pins*, and says how to add the first one.
- **Opacity** and **Level** (both in percent; Level is the brightness trim that *Balance
  levels* sets), **blend mode** (normal, add, multiply, screen) and **crop** are in the
  inspector's *Transform* tab. Drag the crop rectangle on the preview: what it leaves out is
  dimmed, the crop reads in percent, and *Reset crop* goes back to the whole picture.
  *Precise* has each corner by name (*Top left*, *Top right*, ...) with its X and Y in
  projector pixels.

## 3. Sources

*Add media…* opens a file dialog; *Add frame folder…* adds a numbered image sequence; or drop
files anywhere on the window. A dropped song (mp3, wav, flac, m4a, ogg and the other audio
files) is not content: it joins the show's music, and lumap opens Perform on the Music card.

| Kind | Notes |
|---|---|
| Test pattern | Grid, bars, checker, ramp. The grid has a crosshair and a circle to reveal aspect errors: it is drawn at the shape of the surface that shows it, so the circle is round on the wall when the surface is mapped true |
| Solid | Colour with alpha |
| Image | PNG, JPEG |
| Video | Any format `ffmpeg` decodes. The installer bundles ffmpeg; see "Where ffmpeg comes from" in section 7 |
| Sequence | Folder of numbered PNG/JPEG frames, or a GIF, with a frame rate |
| Generator | Twenty-one patterns in six groups, speed and tint: **Edges** (edge chase, outline, scan), **Facade** (bricks, windows, blocks, wireframe), **Nature** (water, fire, aurora, stars), **Party** (disco, kaleidoscope), **Romance** (hearts, candle), **Classic** (plasma, noise, colour cycle, strobe, radar, grid pulse). What a pattern does not light is true black, so the projector throws nothing there. A pattern is drawn at the shape of the surface that shows it; a scene painted from a tall photograph keeps the photograph's shape. The strobe flashes 2.5 times a second at speed 1; above 3 flashes a second (speed over 1.2) the inspector and `lumap validate` warn, because that can trigger seizures in people with photosensitive epilepsy |
| Spout | Windows builds: any Spout sender by name (empty = the active sender) |
| Room view | Other content laid over the camera's picture of the room, each scanned projector showing its share; see "Design on the room" in section 8 |
| Room edges | The room's edges from a projector's scan, in camera space, as content for a room view |

**Looks** are ready-made generators with a colour, speed and blend mode: *Try a look* on the
welcome screen puts one on every surface; the surface inspector's *Looks* section puts one on
that surface (one undo step either way); `lumap new FILE --look NAME` writes the demo with it;
`lumap looks` lists them. Change the generator's tint or speed afterwards like any source.

Video, sequences and generators share a **transport**: play/pause, loop, speed, restart. They
are also parameters (`/source/<id>/play`, `/loop`, `/speed`, `/restart`) so cues, OSC and MIDI
drive them.

## 4. Blending and calibration overlays

Where two projectors overlap, each must fade out across the overlap so the light adds up to
one projector's worth.

1. Place both outputs (section 1) so their rectangles overlap on the desktop by the amount
   the projectors actually overlap on the wall.
2. Press **Suggest blends** in the show inspector. lumap sets left/right (or top/bottom) blend
   widths from the overlap. With one projector there is no neighbour to blend into: the button
   is not offered, and the projector's *Edge blending* starts folded away.
3. In each projector's *Calibration*, set **Test pattern** to *Blend check (white)*: flat
   white, so any band or seam is the blend's fault. Adjust the widths and curves until the seam
   is invisible. The graph under the sliders draws this projector fading out across the overlap
   and its neighbour fading in.
4. **Gamma match**: press *Gamma match* on both projectors (the grey steps pattern), then press
   `Alt+[` or `Alt+]` on the output shown in the canvas until the steps match across the seam.
   The blend gamma is the projector's gamma; 2.2 is typical.

Test patterns are per projector, all in the one **Test pattern** picker: off, grid, crosshair,
colour bars, grey steps, blend check, checker and black. The choice is saved in the project and
never shown in show mode. A pattern reaches the wall through the projector's window; while
that is closed the inspector offers *Show it on the wall*.

### Saved room spots, export & import

Move a projector to a second shelf or venue without losing your calibration:

- **Save spot** (*Tools ▸ Mappings ▸ Save current spot…* in Step 2, *Room spots & backups* under
  Layers, or *Menu ▸ Room mappings*) saves your projector placements, edge blends, surface shapes,
  masks, pins and companion camera scans as a named `.lumap-map.toml` under lumap's config folder
  (`mappings/`).
- **Recall a spot** in one click from *Room spots & backups*, *Tools ▸ Mappings*, or the welcome
  screen's *Start from a saved spot* card. When applied to an open show, surfaces keep their
  existing content assignments by id; new surfaces pick up a default grid/source.
- **Export & Import** (*Export mapping…* / *Import mapping…*, dropping any `.lumap-map.toml` file onto
  the window, or `lumap export-mapping` / `lumap import-mapping` / `lumap mappings` on the CLI) packages
  a `.lumap-map.toml` alongside its `<name>.scan/` folder so you can back up or share room setups.
  If you put the projector back nearly where it stood, recall the spot and run *Check alignment* to
  snap every corner back onto the real edges.

## 5. Cues and show control

A **cue** is a snapshot of every live parameter (opacities, visibility, master, blackout,
output levels, blend widths, transport) plus a fade time.

- **Store this look** in step 4, Show, keeps the live look as a new cue after the selected
  one, with the name and fade typed above it. Cues are cards: click one to select it, then
  rename it (its id, used by OSC, stays), change its fade, **Update cue** with the live look,
  or delete it. Drag a card by its six dots to reorder; right-click for GO, update, move and
  delete.
- **GO** (`Space`, the big GO on the bar across the top of Perform, a cue's own GO button,
  `/cue/go`, `/cue/<id>/go`, a MIDI button, the phone) fades to the next cue: numbers
  interpolate, booleans switch half way. Beside GO, *Next* names the cue it will fade to; the
  running cue carries a *live* pill. GO stops at the last cue rather than starting the list
  again: GO a cue by name to go back. **Back** (`/cue/back`) fades to the cue before the live
  one. **Stop all** freezes a fade where it is.
- The **GO guard** on the same bar (`/show/go_guard`, 0 to 5 seconds, 0 is off) ignores a
  second GO of the next cue that comes that soon after one, wherever it comes from: a doubled
  press does not skip a cue. A cue's own GO and Back are never held.
- **Blackout** (`B`) and **master** are always live and are captured by cues too.

### A list that runs itself

Tick **Then go on by itself** on a selected cue and set *Follow after*: the next cue goes that
many seconds after this one, with nobody pressing GO. A run of such cues is a show on a
timeline: each card shows the time its cue goes instead of its fade, and while the list runs a
clock beside GO says how far in it is, how long it lasts, what plays and when the next cue goes.
**Stop all** (or `/cue/stop`) stops the fade, the cues that would follow and the music; the
look stays as it is and GO carries on with the next cue. **Pause show** (`/cue/pause`) holds the
fade, the next cue and the music exactly where they are, and **Resume show** (`/cue/resume`) lets
them run on from there; a GO ends a pause too. The **Show position** bar beside the clock (or
`/cue/seek <seconds>`) moves the cues and the music together: the cue that is live at that
place goes as if it had gone on time, and the song is moved, not started again. **From the
top** starts again. When
the last cue follows on too, the list loops. A cue goes at the moment it was due, not at the
frame that noticed, so a long list does not drift.

### Music

The **Music** card on Show holds the show's songs in playing order (mp3, flac, wav, m4a, aac,
ogg, opus, wma, aiff). *Add songs* (or drop the files on the window), click a song to move it
up or down or remove it, and set the
**Crossfade**: how long one song takes to fade into the next. *Play music* plays them without
the cues, to hear the order and the fades. GO on the first cue starts the music; a GO on any
cue of a list that runs itself moves the music to that cue's place, so the two stay together.
lumap listens for where the sound really is and makes the cues wait when a song starts late, so
pictures land on the beat they were made for.

Songs are played by `ffplay`, which comes with ffmpeg and is looked for beside the ffmpeg lumap
uses (`LUMAP_FFPLAY` names another). The check before going live says when it is missing or a
song's file has gone. Song files are stored in the project as paths, like media.

### The show maker

**Make the show** on the Show maker card builds a whole show from what is mapped. Every surface
gets a stack of looks, a scanned projector gets effects that follow its real room (the room's
edges traced in light, snow that settles on them, marbles that roll down them), and a cue list
that runs itself brings them in and out, ending in the dark.

A surface the scan found out of the projector's focus (a box close to the lens, say) gets
broad looks only: chases, outlines, wireframes, windows and stars blur away there, so the show
maker puts aurora on it instead. The surface's inspector and the Content step's library say so
in red ("box is out of focus: no text or thin lines"), and also name a surface the scan read
badly over (clipped, washed out by daylight, or soft); hover for the whole story.

With songs in the Music card the show is a choreography. lumap listens to each song for its
tempo, its bars and how loud each stretch is. Scenes change on the first beat of a phrase;
quiet passages get slow fades and calm looks (stars, aurora, rain, candlelight), loud ones get
fast cuts, busy looks and a hit of light on every bar; looks with a pulse (the disco floor, the
edge chase) run at the song's tempo. *As long as the music* ends the show with the last song;
untick it for a length in minutes and the music fades out there. Without songs the show has the
same shape: it starts quietly, builds in waves and comes down again.

Everything the show maker adds is named `show-...`. Making the show again replaces the last one
and leaves the surfaces, content and cues you made yourself alone (your cues stay after the
made ones), and it is one undo step. *Remove made show* takes it out again. The hits are
folded under their scene in the running order: the **+** on a scene lists its own, and *List
hits too* lists them all. Folded or not, they run. The made layers and looks are driven by
the made cues, so Map's layers, Content's media, the command palette and the phone remote's
faders leave them out; tick *Show made show layers* above Map's layers to list them.

What lumap heard in each song is kept in the project, so making the show again (or after
reopening the file) needs no listening. The **Beat & energy** card draws it along the music:
one column a bar, as tall as the bar is loud; click or drag it to hear the music from there.
For the song selected in the Music card (or the one playing) it shows the tempo: **x0.5** and
**x2** fix a tempo heard twice too fast or too slow, and **Tap BPM** takes it from four or more
taps along with the beat. *Keep my surface content* makes the show put its looks on top of
what your own surfaces show instead of turning them off. When the music, a tempo or that
choice has changed since the show was made, the card says *Out of date*: **Rebuild show**
makes it again from what is kept, *Listen again* listens afresh.

### OSC

The *Control from other apps (OSC)* card in Perform, Control: set the port and *Start
listening* (lumap remembers it, 9000 at first), *Stop listening* to close it. The card says
how many messages have changed something, and *Copy /cue/go* copies an address to try. `--osc-port` overrides the remembered port for one run (`0` disables).
OSC keeps running when you open or start another show. Values that are not finite numbers
(NaN, infinity) are refused. The card's *OSC addresses* list
every address. One message per parameter, the first argument is the value; a message with no
arguments means `true`.

```text
/show/blackout bool           /show/master 0..1
/surface/<id>/opacity 0..1    /surface/<id>/visible bool      /surface/<id>/z int
/surface/<id>/corner/<0-3>/x|y 0..1 (quads)
/surface/<id>/crop/x|y|w|h 0..1 (the part of the source shown; kept inside it)
/output/<id>/enabled bool     /output/<id>/brightness|contrast|gamma
/output/<id>/blend/<left|right|top|bottom>/width 0..0.5    /output/<id>/blend/gamma
/source/<id>/play bool        /source/<id>/loop bool    /source/<id>/speed    /source/<id>/restart
/cue/go                       /cue/<id>/go              /cue/stop         /cue/back
/cue/pause                    /cue/resume               /cue/seek <seconds>
/show/go_guard 0..5 s         /music/volume 0..1
/record/start                 /record/stop              /record/toggle    /record/active bool
```

**OSC feedback**: type `host:port` into *Feedback host:port* on the OSC card and *Send
changes back*.
Every change (from the UI, cues, MIDI or the remote) is sent back as the same address and
value, so a TouchOSC or Lemur layout follows the app.

### MIDI learn

1. The MIDI card in Perform, *Control*. The ports list themselves every few seconds
   (*Refresh MIDI ports* lists them at once): a controller that is plugged in gets a
   **Connect** button of its own, or pick one and *Open MIDI port* (saved in settings). A port
   that does not open, or a controller pulled out since, is said on the card, on the bar across
   Perform and in the check before going live. Plugged in again, the controller is opened
   again by itself (in a live show too) and the status line says so; one you disconnected
   by hand stays closed.
2. Pick a **Learn target** (master, blackout, GO, stop, the music and ambient levels, every
   cue, every surface's opacity and every projector's brightness, each with its address), or
   type any address in *Learn address* (*MIDI learn opacity* in a surface inspector fills it
   in). *Fader from* and *Fader to* are the values at the bottom and the top of the fader's
   travel: 0.2 to 0.8 keeps a level between those, and a *from* above the *to* turns the fader
   upside down. Then **Learn fader** (0-127 scaled over that range), **Learn button** (sends
   `true` on press, for GO and restart) or **Learn switch** (`true` on press, `false` on
   release, for blackout and visibility).
3. Move the control. The mapping is saved in the project. Each mapped control has a row: a
   fader's range can be changed there, and *Forget* removes that one control and leaves any
   other control on the same address alone.

### Phone remote

*Start remote* in Step 4 (*Control* sub-tab, or `lumap show … --remote-port 8080`) serves the REX-themed web remote on the LAN; scan the QR code with a phone (also collapsible directly inside Show Mode).

**Who the link is for.** Under *Who is this link for?* pick what the QR code and the address open. Each choice has a token of its own, and lumap holds whoever opens the link to it: a refused request is refused by lumap, not only hidden on the page.

| Link | Opens | Cannot |
|---|---|---|
| *Full remote* | everything, including **Ask** | |
| *Show operator* (`?role=show`) | cues, **GO**, blackout, master, outputs, surfaces, recording | room, companion, game, Ask |
| *Room remote* (`?role=room`) | ambient, room lamp, notices, companion, blackout | cues, master, Ask |
| *Guest remote* (`?role=guest`) | the room lamp and the game pad | everything else |
| *Game pad* (`?role=game`) | the game pad | everything else |

*Copy remote URL* puts the link on the clipboard for a message. The pairing PIN, typed into the page instead of scanning, always pairs the full remote. Stopping the remote makes new tokens, so every old link stops working.

**Which network.** *Remote network* chooses the address the links point at. *Automatic* takes the network a phone is most likely on, and a VPN or a virtual switch (WSL, Hyper-V, Docker, Tailscale) only when the machine has nothing else; pick another when the phone is on a different one, and *Rescan networks* after plugging in a cable or joining another Wi-Fi. The choice is remembered.

**The page.** It stays in step with lumap over one live connection (no polling), so a change made anywhere shows on every phone at once. When the connection drops a slim *Reconnecting...* pill appears at the top, the controls stay where they are, and the page tries again by itself, waiting longer each time; nothing is connected while the phone's screen is off. A request that did not work says so in a line above the thumb bar. Sliders send while they are dragged, at most every 60 ms, and always their last value. Five tabs, each with its own thumb bar:

- **Show** (thumb bar: **GO**, **Stop fade**): master level, cue list with per-cue **GO**, plus enable toggles and level sliders for every projector output and mapped surface.
- **Room** (thumb bar: ambient on or off, lamp on or off): **Hold on wall**, **Auto between shows**, ambient level, sound volume and style pack, **Room lamp** mode, effect, level and colour (the colour is sent as one value, `/lightbar/rgb`), and a quick **Automations** notice (`POST /api/notify`).
- **Companion** (thumb bar: Companion on or off, *Clear card*): moods, quick speech (`Say`), cards, the wall pad to move it (dead zones shown), and a live view of what it sees.
- **Game** (thumb bar: **Left**, **Launch**, **Right**): Room Breaker score, lives and wave, a paddle slider and *Restart game* (`POST /api/game/input`, forwarded over OSC for external games).
- **Ask** (thumb bar: **Stop**, **Undo**): the Claude room assistant. Type and press Enter, or tap a ready-made question. A spinner shows while it works, a bar shows the session's cost against its budget, and a notice says when the show is live and Claude can only look. A step that needs your approval says what it is and warns when it would send a camera photo; with photos turned off in lumap it can only be skipped. **Stop** ends the run, **Undo** takes back everything the last run changed (never during a show).

**Hold to Blackout** sits at the right of the thumb bar on every tab but Game: hold it for a little over half a second to black out, and again to release. A brush does nothing, so the show cannot be blacked out from a pocket.

On a phone the browser only offers some things to pages served over HTTPS, and lumap's remote is plain HTTP on your own network. So over Wi-Fi the screen is not held awake (set the phone's screen timeout for a show), *Hold to talk* does not appear on the Ask tab, and the phone's light sensor is not read. A short vibration answers taps on Android; iPhones have none. The page can be added to the phone's home screen; opened from there it may ask for the pairing PIN once.

API requests use JSON (`GET /api/state`, `POST /api/param {address, value}`, `POST /api/cue/go {id?}`, `POST /api/cue/stop {}`); POSTs must send `Content-Type: application/json` from the same origin, blocking cross-site tabs. `GET /api/v1/events` is the live connection: a `text/event-stream` that sends `state` once, then `patch` with only what changed, `ask` with the assistant's new steps, and `ping` every three seconds. Every request carries the link's token (the page keeps it in a cookie; scripts send `Authorization: Bearer <token>`), and each token is held to its role.

## 6. Show mode

**Go live** in the top bar checks the show first ("N of M checks ready", scrollable): projectors on their displays, content on every surface, ffmpeg when there is video, the show saved, cues to fade between, the music's files and player when the show has songs, and—when a scanned show opens or goes live—an automatic white/black camera check confirming no projector moved since its scan (offering *Check position* or *Re-align*, and reporting *Cannot tell* non-blockingly in bright daylight), listing heaviest sources if FPS drops. Camera scans, checks, and recordings also wait patiently with a clear *"wake the phone and open its camera app"* prompt until a sleeping camera sends its first real picture. Each line ticks or offers a one-click fix; *Go live anyway* is always there. The check also says when blackout is on, the master is at 0, a picture or film a surface shows is missing on the disk, the ambient sound has no player, OSC would not listen, MIDI is mapped but not connected, Eco is on, or one of several cameras sends no picture. `F10` opens the same check and, pressed again, goes live; `lumap show project.lumap.toml` starts live. Editing is locked, every enabled output opens where it is placed, OSC/MIDI/remote stay live, overlays are hidden, and autosave pauses. Going live does not change the screen: the Perform console stays, under a **LIVE LOCK** bar. Its safety bus keeps **GO** (with an optional *GO guard* that ignores a doubled press), **Back**, **Stop all**, the countdown with **Cancel countdown** and *GO NOW*, the fade bar, **Panic blackout**, **Master**, **Music level** and the VU meter (it meters what plays through lumap's own mixer, songs and ambient sound alike; the music level, a blackout's mute and a pause reach a song while it plays. Only when the mixer cannot open a sound output do songs fall back to one ffplay each, with no meter and a level that changes from the next song); under it are a live monitor of every projector, the health of camera, MIDI, OSC, remote, sound and power, and what a controller last sent (the last MIDI message and the last change), so a fader that is moved is seen to arrive. The cue list stays on the left (GO a cue; storing and editing wait for the unlock), with **Record show**, **Wall Sim**, **Ambient & sound**, the playlist and the collapsible **Phone remote** QR on the right, an Escape countdown banner on first `Escape`, and a two-tap **Unlock editor** button for touchscreens. Keyboard controls remain `Space` (GO), `B` (blackout), `A` (ambient), `R` (record), `?`, `F10`, and double-`Escape` (or two taps on **Unlock editor**) to unlock.

While a projector window is open, in show mode or not, lumap holds the computer's displays on:
a show that runs on cues, OSC, MIDI or the phone remote is not blacked out when the system's
"turn off the display" minutes run out, and the computer does not lock itself in the middle of
it. The hold ends when the last projector window closes. This works on Windows and macOS; on
Linux turn screen blanking off yourself for the show. A lock that a company policy forces after
a fixed time is not lumap's to prevent.

If the graphics card stops answering (a driver that hangs, a display that reconnects), lumap
starts itself again with the same show, its projector windows and show mode, and says so in
the status line. Edits since the last save come back from the autosave. A cue list that was
running is not resumed: press GO.

`--restart-on-stall 5` relaunches the process if the render loop stops beating for five
seconds. Autosaves go next to the project; on the next open lumap offers to recover one.

- **Live frame rate & busy warning.** The status bar and show-mode screen show the live
  frame rate and slowest frame part (turning warning colour under 30 fps; hovering shows per-part
  milliseconds and the heaviest sources). If a live show stays below 20 fps for several seconds,
  the screen and go-live check warn `"The computer is busy: playing at N fps"`.
- **AI Companion (`lumap.companion.v1`).** Step 4, Show includes *AI Companion* for plugging any
  assistant (HTTP/OSC/Lab or Python/Node SDK) into mapped room surfaces with an uploaded face or
  expressive avatar, speech bubbles + TTS, camera user tracking, automatic blurry/shadowed/cluttered/user
  dead-zone avoidance, show-pause & inactivity sleep options, adaptive bubble text scaling on soft
  walls, incremental event polling (`/api/companion/events`), granular simulated-wall vs. clean vs.
  masked AI vision feeds (*Leave out blurry/shadowed/unmapped zones*, per-surface allow/block
  policies, camera privacy guard, and live *Preview what your AI sees*) (see [the Companion guide](companion.md)).
- **Automations (`IFTTT`).** Step 4, Show includes *Automations (IFTTT)* for `WHEN -> IF -> THEN`
  rules triggered by notifications, cues, sun events (`sunset`/`sunrise`), weekday schedules,
  battery low, Wi-Fi loss, empty room timers, music changes, projector drift, camera zones,
  or controller buttons. Rules pause while a show runs unless *Run during show* is checked, show
  when they last fired, include five one-click templates, and can be tested live with *Try it*.

### Ambient: between shows

- **Solar day parts.** Under *Ambient*, *Day parts* can stay on *Fixed hours* or switch to
  *Follow real sun* (NOAA calculation from latitude/longitude or a timezone guess) so Dawn,
  Golden hour, Dusk and Night move with today's real sunrise and sunset.

A room that is always on needs something on the wall when no show runs. That is the ambient
scene: a clock on the round lamp, a slow look on the doors. Step 4, Show has its card,
*Ambient*, above the controllers.

- **Pieces sit on mapped surfaces.** *Add to ambient* puts one piece (a clock with hands or
  digits, a look, any content of the show) on a surface. The piece borrows that surface's
  shape, cut-outs and level, so re-mapping the surface moves its piece with it. Adding or
  removing a piece never touches the others. *Use what is on the wall* makes a piece of
  every surface that is lit now.
- **The clock.** Its settings are in the content inspector: hands or digits, seconds, 12 or
  24 hours, its colour, a *Clock glow* (a soft halo round the strokes, like a lit sign) and
  *Wide digits*, which draws the digits three times as wide as tall so they fill a shelf or
  the dark space under a counter instead of sitting small in a square. Put a clock where the
  projector is in focus and the surface is dark: that is where it can be read.
- **Two modern faces.** *Orbit* is a dial of hour dots and two hands, with the minute counting
  down round the rim as a ring of dots that a bright one eats, one a second; the whole ring
  comes back when the minute turns. *Pulse* is hours and minutes in large digits with a colon
  that ticks and tocks (both dots swell every ten seconds) and a row of twelve dots under it
  that goes out five seconds at a time. Neither shows seconds as numbers, so they read from
  across the room. They are square: give them a square place.
- **One switch.** The top of the Ambient workspace has the room's one switch: *On Now* (on the
  wall now, until switched or a GO), *Auto Between Shows* (it comes by itself whenever the
  room is quiet while live) and *Off* (it stays away until asked for).
- **Atmospheres.** *Warm room*, *Desk focus*, *Calm night* and *Rainy day* are whole scenes in
  one click: a look behind everything (a *Backdrop*, which clears behind clocks and panels),
  a few widgets (a clock, what is playing, the room's devices), a style pack, the room lamp
  held at the atmosphere's shade, and a built-in sound (a fire, rain on the window, a night
  garden, a focus hum) that lumap makes itself, with no file to find. On a room mapped as one
  surface the widgets each get their own part of it, never overlapping, placed where the
  projector is sharp (from its scan); with more surfaces they go onto the others. An
  atmosphere replaces the scene as one undo step and works live, from the LIVE LOCK console
  and Perform's *Room ambient* too, with the scene's *Ambient theme* and brightness.
- **The room canvas.** Under the switch is the room as one projector sees it, its surfaces
  outlined and the pieces on them. A click picks the piece under it, never the show's surface
  beneath (on the main canvas too, while the Ambient workspace is open). Drag a picked piece
  that keeps to a part of its surface to move it. Drag a chip onto the room: a clock or a bar
  becomes a new piece in a free, sharp part of the surface it lands on; a look replaces what
  the piece there shows; a sound is given to the piece there. A click on a chip drops it in
  the middle of the picked piece's surface.
- **The piece inspector.** The picked piece opens under the canvas: *Piece visible*, *Piece
  backdrop*, *Piece blend*, *Bring forward* and *Send back* (its place in the stack), *Whole
  surface* for a piece in a part of one, *Piece sound* (silent, a built-in sound, or its own
  file), a strip of the 24 hours where several parts of the day are picked at once (*All day*
  clears them), and its *Layers*: looks over it, each shown or hidden, with its own strength,
  blend and place.
- **Kept in the room.** The scene is the room's, not only the show's: it is kept beside the
  settings (`ambient-room.toml`) whenever it changes, and a new show, a show opened without a
  scene of its own and the next start of lumap all take it back, with the projector it is on.
- **When it plays.** With the switch on *Auto Between Shows* and lumap live, the scene fades in
  once the room has been quiet for *Comes back after* seconds (20 at first). GO takes it away
  within a second and the show plays; when the cue list has run out, or was stopped, the wait
  starts again. A list stepped by hand keeps the room until its last cue. Going live with
  the scene switched on brings it up at once. Blackout is black, always. A scan, a test
  pattern or a calibration overlay takes the wall at once and gives it back afterwards.
- **By the time of day.** Each piece has a choice beside it: *All day*, or one of eight parts
  of the day: *Dawn* (5 to 7), *Morning* (7 to 10), *Midday* (10 to 13), *Afternoon* (13 to
  16), *Golden hour* (16 to 18), *Dusk* (18 to 20), *Evening* (20 to 23) and *Night* (23 to 5).
  A daylit room needs bolder, brighter pictures than the same room at dusk or after dark, so
  put one for each on a surface and the clock picks; the swap happens on the hour, at once. A
  part of the day with no piece of its own shows only the pieces marked *All day*, such as a
  clock. Any other hours can be written in the show file (`hours = { from = 6.5, until = 9.0 }`
  on the piece; `until` may be past midnight).
- **By hand.** *On Now* (the `A` key, the phone remote's Ambient button, `/ambient/on`)
  shows it, while editing too, to see it on the wall; *Auto Between Shows* or *Off* sends it
  away.
  `/ambient/hold 1` keeps it off until `/ambient/hold 0`.
- **Its own brightness.** *Ambient brightness* is the scene's level; the show's master and
  the cues do not touch it, so a show that ends dark still hands over to a lit room.
- **While live.** Everything on the card works in show mode, and is written into the show
  file a couple of seconds after the last change: the room does not have to stop to get a
  clock, and a restart brings the scene back as it was left.
- **Sound.** A piece can make a sound (birdsong on the window light, a pet's footsteps, rain on
  the hallway). It is heard from where the piece is: more in the left speaker for a piece on
  the left, and quieter and duller the farther away it is, so a bird down the hallway sounds
  far off. A sound can follow a track (where a character is at each moment of its film), so it
  moves with what is seen and goes muffled while the character is behind a door. Sounds play
  while the scene is up and stop when a show takes over. *Ambient sound* in the top bar and on
  the show-mode screen (the `M` key, `/ambient/sound`) mutes or hears them all at once;
  *Ambient sound level* sets how loud. In the Ambient workspace, each piece has a
  **Customize** button that opens a drawer under it: its own style (*Piece style*), whether it
  is a *Backdrop* that dims behind clocks and banners, and its sound (pick an audio file, set
  the piece's level and near-to-far distance (`depth`), attach or clear a spatial JSON track,
  and preview the sound once). **Settings** beside it shows what the piece shows in the panel
  on the right; *Back to Ambient* there returns to the room lamp. The phone remote also surfaces ambient sound mute and level controls whenever pieces have
  sound. Each sound is made ready once with ffmpeg the first time
  it plays (a few seconds), into the computer's temporary folder.
- **Notifications banner.** *Notifications banner* in a piece's content menu (or
  `"content": {"kind": "notifications"}`) shows the computer's own notifications as they
  arrive: each scrolls across its surface in large letters, twice, and the band goes clear
  again. Put it on a flat, wide place people can
  read from the room, such as the tops of the doors, and give `wide` (how many times as wide as tall the place is, 4 when not given) so the letters keep their shape. Only notifications that come after
  the show opened are shown, the words go to the wall and nowhere else, and hiding the piece (or
  taking it out) keeps them off the wall. Windows only for now.
  A notification that carries a picture (a photo or GIF sent through Phone Link, for one) shows
  it at the head of its words, whole and in its own shape, filling most of the band's height
  (*Picture size*, `picture_scale`, 0.92 of the band when not given, `/source/<id>/picture_scale`;
  a very wide picture is fitted, never cropped), travelling with them on every pass; a GIF plays
  as it goes. It is shown in its own colours, never tinted, held under *Picture brightness*
  (`image_peak`, 0.6 when not given, live as `/source/<id>/image_peak`) so a white photo cannot
  light the room: the cap scales the picture's OKLab colour evenly, so hues and saturation stay
  as they are, and a gentle contrast lift helps it read on a grey wall. It fades in and out with
  the words. A picture that is still arriving is waited for a few seconds, and the notification
  comes with it. Untick *Show notification pictures* (`images = false`, `/source/<id>/images`)
  to keep pictures off the wall and show the words alone.

  *Banner style* (`style`, `/source/<id>/style`) is `rich` when not given: a small spark and a
  pulsing dot (the new-badge, gone after the first pass) lead the line, then the app's name in
  small capitals inside a rounded outline in the app's colour, the title in bold with an
  underline in the same colour, a small dot, and the rest in regular weight, all on a faint
  plate of that colour (about a tenth of full light, its ends feathered) so the words read on a
  grey wall. A slow glint passes over the letters once a pass. Every app has its own colour, the
  same every time, from its name (*A colour for each app*, `app_colours`, on when not given,
  `/source/<id>/app_colours`; off, every app is amber); with a framed picture the words take
  the frame's colours instead. *Banner entrance* (`entrance`, `/source/<id>/entrance`) is how
  a new notification comes in on its first pass, all over in under a second: `sweep` (the
  default, a soft bar of light runs along the band and leaves the words behind it), `rise` (the
  letters rise into place one after another) or `none`; the underline draws itself as it comes.
  *Backing plate behind the words* (`plate`, on when not given, `/source/<id>/plate`) turns the
  plate off. `plain` is the banner's first look: one line in one weight, the app's name in amber.
  Nothing is ever brighter than the words' colour, and the bright lights (the spark and the
  dot) are a few hundred pixels of the band. No dash is ever drawn: a dash in a notification
  becomes the banner's dot (a pause) or a hyphen (a range such as 10-12).

  *Frame notification pictures* (`frame`, on when not given, `/source/<id>/frame`) puts the
  picture in a dark mat and a thin frame with a soft glow that fades into the wall, the mat 8 %
  and the frame 4 % of the picture's short side, the mat's bottom a quarter heavier, as framers
  do. The frame's colour comes from the picture. lumap finds the picture's five main colours
  (k-means in OKLab, a perceptual colour space, vivid areas counting a little more) and takes
  its accent: the most colourful one that covers a fair share of it. *Frame colour*
  (`frame_harmony`, `/source/<id>/frame_harmony`) turns that hue round the colour wheel:
  `complementary` (opposite), `analogous` (30 degrees along), `split` (150 degrees, beside the
  opposite), or `auto` (the default), which answers a grey or one-colour picture with its
  complement and calms a busy, saturated one with a neighbour, and uses split between them. A
  grey picture's hue comes from the letters' colour, else the app name's amber. The frame's
  lightness is then the one nearest a mid-light that stands clearly apart from the picture's
  outer edge and reads against a dark wall, and its colour is kept inside what the projector
  can show by lowering only its strength, never its hue or lightness. The mat is a near-neutral
  dark, tinted toward the accent so the eye goes to the picture. *Words follow the frame colour*
  (`text_follows_frame`, on when not given, `/source/<id>/text_follows_frame`) draws the app's
  name in the frame's colour and the words in a lighter tint of it, so picture, frame and words
  read as one.
- **Notifications glow.** *Notifications glow* (or `"content": {"kind": "notice_glow"}`) is
  the banner's companion for places too far or too soft for words, such as doors seen down a
  hallway. At each notification the whole surface flashes twice, quickly and up to `peak`, 0.42 s
  apart (under three flashes a second), so it is noticed from across the room; then a warm swell
  blooms from the surface's centre and rings ripple out from it; the surface then breathes with a slow heartbeat for exactly as long as the
  banner takes to scroll the words across, and fades out over a second and a half. Another
  notification mid-glow swells again from where the light already is. `peak` caps how bright
  it gets (0.6 when not given, live as `/source/<id>/peak`), `color` is its colour (the
  banner's amber when not given), and `speed`, `passes`, `wide`, `images` and `style` (`/source/<id>/style`)
  must be the banner's so the two keep time (the menu copies them from the show's banner). It is clear while idle.
- **Now playing.** *Now playing, atelier* (or *minimal*, *neon*, *retro*) in Step 3's *Widgets*
  library or Step 4's Ambient menu (`"content": {"kind": "now_playing", "style": "atelier"}`),
  displays the active track playing on the computer (title, artist, app, album art thumbnail, and
  timeline progress via Windows Media Transport Controls), an animated harmonic spectrum
  visualizer, and the system master speaker volume and mute status (via CoreAudio) under a safe
  `peak` brightness cap (0.75 by default). Every setting (`style`, `show_art`, `show_visualizer`,
  `show_volume`, `show_progress`, `color`, `peak`, `wide`) works live through `/source/<id>/*`
  or the *Settings* button on any ambient piece row.
- **Built-in scenes and optical illusions.** Step 3's Content Library now includes *Scenes*
  (*Astrolabe vault*, *Kyoto rain window*, *Cathedral corridor*, *Kintsugi moon*, *Cove molding*,
  *Water caustics*, *Cartographer compass*, *Abyssal hallway*, *Orbital airlock*,
  *Escher stairwell*, *Bioluminescent jelly*, *Monolith rift*, *Floating Saturn*,
  *Nocturnal alley*, *Tesseract prism*, *Clockmaker workshop*, *Neon subway portal*,
  *Paper-cut forest*, *Ukiyo-e torii storm*, *Cathedral stained glass*, *Lantern attic village*) and *Illusions* (*Cafe wall*, *Barber pole*,
  *Infinite shaft*, *Spinning column*, *Stepping feet*, *Lilac chaser*, *Waterfall drift*),
  bringing forty-five ready-to-use looks out of the box alongside click-or-drag *Widgets*.
- **Device status.** *Device status, orb* (or *minimal*, *neon*, *retro*) in a piece's content
  menu, or `"content": {"kind": "device_status", "style": "neon"}`, is a live panel of the
  computer's battery, its Wi-Fi and the phone's battery, each with a big number and a small
  label under it. The four styles: *Orb*, a glass orb of liquid at the charge, a beacon whose
  rings light with the signal, and a phone filling up; *Minimal*, clean line icons inside a
  thick ring gauge; *Neon*, glowing tube outlines that flicker as they change; *Retro*,
  pixel-art segments and LCD digits. Each state shows itself: charging flows and pulses up,
  full glows calmly, low (under 20 %) breathes amber, critical (under 8 %) pulses red once a
  second without ever flashing the whole panel, a battery just taken off the charger says
  *unplugged* for a few seconds, strong, fine and weak Wi-Fi light three, two or one ring (weak
  ones stutter), and offline Wi-Fi or a phone that is not linked is dim, crossed through and
  slowly fading in and out. Plugging in sends a spark up into the icon; every other change has
  a short ring of its own. In the inspector: *Status style*, *Status layout* (by the place's
  shape, in a row or in a stack), a tick for each item, *Show status labels*, *Show the network
  name* (off by default: the network's name stays off the wall), a colour of its own (amber and
  red stay for warnings) and *Status brightness* (`peak`, 0.75 when not given). Every one is a
  live address: `/source/<id>/style` (`orb`, `minimal`, `neon`, `retro`, or 0 to 3),
  `show_laptop`, `show_wifi`, `show_phone`, `show_labels`, `show_ssid`, `color` (`#rrggbb`, or
  `auto` for the style's own), `peak`, `layout` (`auto`, `row`, `stack`) and `wide` (the
  place's width over its height, measured when the panel is put on a surface). On Windows the
  battery is read through WMI, the Wi-Fi through `netsh`, and the phone's battery from the card
  Phone Link writes for the Start menu, of which only the battery line is ever read; nothing is
  logged. It is read every 20 seconds on a thread of its own while a panel is shown. Other
  systems show every item as unknown for now.

A clock shows the computer's local time and follows summer time. A piece whose surface or
content was deleted goes with it, in the same undo step.

### After a restart: keep the room running

A room that is always on has to come back by itself when the computer restarts (an update, a
power cut), with nobody at the keyboard. Open the show, save it, then tick **Settings ▸ Keep the room running ▸ Keep the room running (start with Windows)**. While active for the open show, the bottom status bar shows a subtle **Keeping room** pill. From then on, when you sign in to
Windows, lumap runs

    lumap show "D:\Rooms\lounge.lumap.toml" --start-up --restart-on-stall 30

and the room comes back on its own:

- **Live, with the ambient scene up.** Show mode at once and the ambient scene on the wall,
  even if the room switch is *Off*, until the first GO. A show with no ambient scene goes
  live as it is.
- **Each projector on its display.** Every enabled output opens on the display it was placed
  on. A projector often wakes after Windows has signed in: until its display is there the
  window waits on the main screen, and lumap looks for the display every two seconds and moves
  the window onto it, full screen, the moment it arrives. A display that Windows numbered
  afresh (`DISPLAY3` where it was `DISPLAY2`) is found where it was on the desktop.
- **The camera when it answers.** The show's own camera is used. A phone camera is often
  locked or asleep for a while after a restart: nothing waits for it. Camera content is black
  until its first picture and is tried again by itself; the ambient scene, the cues and the
  controllers run meanwhile.
- **A watchdog.** If the picture ever stops drawing for 30 seconds lumap starts itself again.

Untick the box to stop it. Windows lists it in Task Manager ▸ Startup apps as *lumap*. The
installer offers the same, *Start with Windows: go live with the show opened last*, which runs
`lumap show --start-up` with no file: the show opened most recently. A show already chosen in
Settings is kept when lumap is installed again or updated. Other systems are planned.

**Changes made live are kept.** A projector's own settings changed while live (from the phone
remote, OSC, MIDI or the lab), such as a soft edge's width
(`/output/<id>/blend/<edge>/width`), the blend gamma, brightness, contrast or gamma, are written
to the show file by themselves two seconds after the last change, when show mode is left, and
when lumap closes, so a restart does not lose them. Only those values are written: an edit
made before going live and not saved stays unsaved, and the master, blackout, surfaces and
cues as they stand live are not saved.

## 7. Settings and files

Preferences live in `settings.toml` in the OS config directory (`%APPDATA%\lumap` on
Windows; `LUMAP_CONFIG_DIR` overrides): recent files, OSC port, MIDI port, OSC feedback
target, remote port, grid, snap, edit-on-wall, autosave interval, ffmpeg path and whether to
skip the welcome screen. *Start with Windows* is not kept there but in Windows' own list of
start-up apps (see *After a restart* in section 6).

### Where ffmpeg comes from

Video needs `ffmpeg` and `ffprobe`. lumap looks, in order, at the ffmpeg path in the settings
(the `LUMAP_FFMPEG` environment variable; `LUMAP_FFPROBE` names ffprobe separately), then at
`ffmpeg\ffmpeg.exe` or `ffmpeg.exe` beside its own executable (the copy the Windows installer
ships), then at the PATH. The show inspector says which one is in use. The bundled copy is an
LGPL build; its licence and origin are in `ffmpeg\LICENSE.txt` and `ffmpeg\VERSION.txt` next
to it.

### Updates

Once a day, and never while show mode is on or an output window is open, lumap asks GitHub
whether a newer release exists. The show inspector's *Updates* setting decides what happens
next: *tell me* (the default) shows a line in the status bar with Download, Later and Skip;
*download, then tell me* fetches the installer first and offers *Install and restart* once it
has been checked against the release's SHA-256; *never check* turns it off. *Check now* asks
at once. Installing always asks: lumap saves, closes, the installer replaces it and opens it
again. Later keeps the offer quiet for a day; Skip never offers that version again. Developer
builds (any version that is not `x.y.z`) do not update. Downloads live in
`%LOCALAPPDATA%\lumap\updates`.

Projects are TOML with a `schema_version`; older files are migrated on load and
`lumap migrate` rewrites them. Media paths are stored relative to the project file when
possible. `lumap validate` reports every broken reference or degenerate warp.

## 8. The camera

A webcam that sees the whole wall lets lumap scan the room, find surfaces and react to people.
A laptop's own camera sitting on the projector works; a USB webcam on a tripod sees more of the
room's shape. On Windows, allow desktop apps to use the camera (Settings ▸ Privacy ▸ Camera).
The camera only runs while something uses it: its picture where you can see it, a scan, room
content, or a zone or gesture that drives something. It starts in the background, so a phone
that takes seconds to answer does not hold up the editor or the projectors; until its picture
arrives the place for it says *Starting the camera*. The cameras are looked for in the
background too: a camera card says *Looking for cameras* until the list arrives, and *Refresh*
keeps the list it has until the new one is in. Pictures never leave the computer.

**Scan the room** (step 1, Setup ▸ Camera). Pick the camera, *Look through it* to aim it so
every projector's picture is inside the frame, then *Scan the room*. Each projector in turn
shows white, black and stripe patterns while the others stay black: about twenty seconds each.
Keep the camera still and stay out of the light. Lights on or off, lumap measures the room's light and adjusts to it, and the scan sheet says what it sees. The result per projector is kept in `<show>.scan/<projector>/`
(`photo.png`, `camera.png`, `white.png`, `black.png`, `cam2proj.png`, `scan.toml`) and the
projector remembers its folder (`scan = "…"` in the project file).
Beside *Scan the room*, *Check & fine-tune...* opens the Calibration Studio on its checklist
(before any scan, on the camera check and Quick Scan): *Check projector drift*, *Check
alignment*, *Check position*, *Check glare* and *Sharpen unsure spots*, each with a line on
when to use it. A connected controller gets one row wherever it is shown (this card, the scan
results, the controller card, the Light Bridge): *Located*, *Not located yet* or *Controller
off*, and one *Locate controller* button.
*Check alignment* runs a two-second check per projector. A scan started before the camera is
ready waits for it and says why if the camera never starts: twenty seconds for a camera that
has said why it will not open, 45 for one that is still starting (a phone on a busy computer
can take half a minute).

**A camera on its side.** A phone mounted in portrait sends the room on its side, often
between black bars. Under the camera in Setup, *Rotate left* and *Rotate right* turn its picture
a quarter at a time and *Mirror* flips it; each turn also finds the black bars and cuts them off
(when the picture is too dark to tell, the bars stay as they were). The card says how the
picture is set (*turned 90 degrees, black bars cut*). Once a projector is scanned, lumap knows
which way its top is in the camera's picture: when that is not the picture's top, the card
offers *Rotate to match the projector*. The turn is kept in the show (`[camera.view]`: `turn`,
`mirror`, `crop`) and applied the moment camera pictures come into lumap, so the Camera step,
the room view, scans, checks, lab photos and recordings all see the room upright. A scan is
made in the upright picture, so turning the camera puts the scans taken the other way out of
use (the card says *scan again*); they stay on disk, and turning back brings them back.

**Scanning in daylight.** In a sunlit room the camera exposes for the dark things, so pale
walls and doors sit near the top of its range and the projector adds only a few levels to them:
a normal scan cannot tell its stripes apart there and leaves them unread. A *careful* scan reads
them. It photographs each stripe slowly (it waits 1.8 s after the camera shows the pattern, then
takes the median of seven frames, which leaves noise and a stray late frame out), reads
stripes that differ by as little as three levels, leaves out the finest three stripe pairs, and
keeps places that read only the coarse stripes, each known to within a band up to 32 projector
pixels wide. It takes a few times as long: about a minute and a half to several minutes a
projector, with the time left on the sheet. A scan turns careful by itself once the white and
black photos show a bright room where much of the projection is washed out (the header then
shows *careful, for daylight*); tick *Scan carefully (slower, for daylight)* under *Scan the
room* to ask for it whatever the room, or press *Try again carefully* when a scan fails. A
careful scan of a projector that already has a scan, from the same camera and place, is laid
over it: it fills the places the earlier scan could not read, and the finer reading of a place
wins where both read it. The lab asks for one with `{"careful": true}` on `/lab/scan`.

**Watching a scan.** The scan sheet shows what lumap learns as it learns it, in two pictures.
*On the wall* is the camera's live picture with the projector's own pixel grid drawn over the
real wall: every stripe pair the camera reads adds the lines between its stripes, which are
exactly where projector columns and rows land, so the grid doubles (1 line, then 3, 7, 15, 31)
and bends over corners and around objects. The middle and quarter lines carry their pixel
number. The room outside the projection is dimmed; a hatch in the warning colour marks parts of
the projection the camera could not read. *Through the projector* is the same wall from the
projector's point of view, developing like a photograph out of the camera's colours: bars
while the stripes across are read, then tiles that sharpen into the picture. Parts the camera
cannot see stay dark and dotted, so a cut-off edge shows early. Point at a spot in either
picture and the other shows where that spot is, as a box that shrinks pair by pair.
Under the pictures: how exactly every pixel is placed so far (*Every pixel placed to within
±60 px across, ±540 px down*, halving as the scan goes and stopping where the camera's eyes
stop); a ladder with one rung per pattern, filled by how clearly the camera read that size of
stripe (hollow: too fine for this camera, lumap fills in from the wider ones; a dot: the pair
was photographed twice); what the camera is doing with the pattern that is up (*Projected*,
*Seen*, *Steady*, *Photographed*) with its measured delay; and what the white and black photos
said about the room's light and how much of the view the projection fills.

**Aiming the camera.** If the first two photos show a view that would spoil the scan (the
projection runs off the picture, is tiny, or cannot be seen) the scan stops before the stripes
and the sheet becomes an aiming aid. The projector stays white; the projection's outline
**How the scan checks itself.** When a scan ends, lumap looks over what it read before it says
it is done. It cuts the projector's picture into squares of about 64 pixels and scores each for
doubt: places it read nothing or only guessed, places that read only the coarse stripes,
readings that disagree with their neighbours, glare (the camera clipped white), places the
daylight washed out, places too dark to read, and the edges of things standing in front of
others, with a little more weight where a surface's outline runs. Doubtful squares of the same
kind join into boxes, and the worst are checked again close up, one by one, each with settings
of its own: glare is lit dimmer (a glossy white box at 110 of 255, or lower where it still
clips) on a black surround, dark and washed-out places at full brightness photographed slowly,
an edge with finer stripes. Before any stripe, the box is lit and then dark: where the projector
brightens it by less than three grey levels (pale paint far off in daylight) the place is left,
"too bright here to read". At most six places and about four minutes. The sheet says *Checking
3 unsure places close up: the white box (glare), ...* with the time left; *Skip the close-up
checks* stops them. A close-up is merged only where it agrees with the map around it: a finer
reading replaces a coarse one, a hole is filled, and where it disagrees (a camera knocked
between the two) it is flagged and the scan is left as it was. `scan.toml` lists each place
checked, why, with what settings and what it changed (`[[closeups]]`). Untick *Check unsure
places close up after a scan* in Settings to turn it off. *Scan closer* in a surface's
inspector checks that one surface close up whenever the room is not showing.

follows the camera as you move it, a bar and an arrow mark each side it runs off, and a dashed
frame shows how much of the picture to fill. When the view has looked right for a second and a
half the scan checks again by itself (once per projector; after that, *Check again*). *Scan
anyway* scans with the view as it is.

**What it found.** When the scan lands, the sheet shows the wall as the projector sees it with
the room's edges glowing on it, the found surfaces drawing themselves in with their names, and
everything standing off the wall shaded by how far it stands off (point at it for the distance
in projector pixels; *Shade what stands off the wall* turns the shading off). Beside it: how
much of the projector the camera saw, the surfaces found, how long the scan took. *See them in
Map*, *Use measured blends* and *Close* are where they were.
At the same moment the scanned projectors play it **on the real wall** for a few seconds: a
line of light crosses the wall and leaves the room's edges glowing exactly on the real edges,
then the found outlines draw on, and the show comes back. It is the proof that lumap knows the
room, and an honest check: outlines that sit beside the real edges mean the camera or the
projector moved, so scan again. *Show it on the wall* plays it again. It never plays in show
mode.

**A phone as the camera.** A phone streamed as a webcam (over USB or Wi-Fi) works, and lumap
allows for what it does differently. Its picture arrives late, and over Wi-Fi not equally late
each time; on a busy computer it can freeze for seconds and then run several seconds behind.
The scan watches the projector's light in the camera's picture, pixel by pixel, and photographs
each pattern once it sees the camera show it, however late that is. Only stripes finer than the
camera can resolve are timed instead, by the delay it has measured. The scan sheet says when
the camera runs behind; a scan through a slow phone takes longer, not worse.
A hot phone on a computer that is busy with other work can run twenty seconds behind and more.
So the scan starts each projector black, then white, and takes its white photo only once the
camera shows the light coming on (it waits up to 30 s, and the scan sheet says it is waiting).
A camera that froze through that black never sees the white arrive: the scan then holds black
until the camera shows the light go out, and starts again from there, so only a camera that
shows neither is told it cannot see the projector.
Black is then given twice the delay white needed, and never less than ten seconds. A scan
through a camera that far behind is as true as any other, but each of its 46 patterns waits out
the delay: allow ten minutes and more, or close what keeps the computer busy and let the phone
cool down.
A phone also keeps adjusting its exposure for a few seconds after the white pattern, which is
not taken for black arriving: black is photographed once the projector's light has gone out.
A stripe photo taken before a late frame arrived shows up as a pair with no contrast, and that
pair is photographed again. When the phone's camera stops or the link drops it sends a paused
screen: the scan waits for the room to come back (half a minute at most) and carries on by
itself. A phone that has locked itself sends a padlock instead of the room, and a scan started
then waits the same way before it lights anything: unlock the phone and the scan begins. Keep
the phone unlocked with its camera open, and set its screen to stay on for as long as you scan
or run a show with its picture: most phones lock themselves after a minute or two.
A phone whose camera has stopped (too hot, taken by another app, put away) goes on sending
something that is not the room: plain black, or a crossed-out phone on black, for as long as
lumap keeps the stream open. Outside a scan lumap notices after eight seconds of that, says so
on the camera card, and opens the camera afresh, which often brings the room back by itself.
A sign (a spinner, a padlock, a crossed-out phone) is left up for half a minute first: a
spinner means the phone is still connecting, and opening it afresh would only make it start
again. If the room does not come back, the phone needs you: unlock it, let it cool, open its
camera again. lumap goes on trying after 16, 32 and then every 60 seconds, and the card says
the camera is sending no picture until one arrives.
If the phone locks or drops off the network outside a scan, the camera card says why it will not
start and lumap keeps trying in the background, every few seconds, without slowing the editor
or the projectors: unlock it and the picture is back within about eight seconds.
Anything else in the camera's view (a television, a window, someone walking past) is ignored
once the projection is found: only the part of the picture the projector lights is watched.

**Whole room** (step 2, once any projector has a scan). The toolbar's one *View* switcher
chooses what the canvas shows: *Projector* is one projector's own picture, and once a scan
exists it also lists *Whole room*, each extra camera and each audience seat (before a scan
they are not listed: there is nothing to draw them from). *Whole room* shows the room as the
camera sees it: the scan's photo, lit by what every scanned projector is showing, with each
surface outlined where it lands in the room and named. Click a surface to select it; its
handles are edited back in the projector's own picture (pick *Projector* in *View*). The
picture is redrawn a few times a second.

**Map with the wall** (step 2). The toolbar is in groups: *+ Add* (a surface, a cut-out, a
straight screen), *Tools* (what works on the scan's wall photo, and *Mappings*), *Overlays*,
*Snap*, *Edit on the wall* and *Fit view*. *Wall photo* (in *Overlays*) draws what the
projector sees over the canvas (slider for strength). With snapping on (S), corners snap to
real corners and edges.
*+ Add ▸ Straight screen* adds the biggest screen that looks upright and rectangular from
where the camera stood, however the projector leans: *Whole picture* squares up the whole
projection (what stands in front of the wall is lit too), *Clear wall only* keeps to wall with
nothing in front of it. Put the camera where the audience sits before scanning, then fine-tune
the corners by hand if you like.
*Tools ▸ Find surfaces* shows what the scan found as dashed outlines: click one, then *Use only
this* or *Combine all into one*. *Tools ▸ Pick Surface*: click anything on the photo to outline
it, then *Make a surface* or *Cut it out of* the selected surface. The strip of the tool in use,
the found areas and the *Simulate room optics* pill are stacked in the canvas's top-left corner,
so none covers another. *Hands* appears beside *Edit on the wall* while that is on: pinch near a
corner on the wall to grab it. A quad surface's inspector also offers the *Fit to scan* menu:
*Snap to edges* (pulls each side onto the strongest edge in the white scan photo), *Make level*
(squares a tilted rectangle to real horizontal and vertical on the scanned wall) and *Square to
the object* (a rectangle on the object as the camera sees it). The inspector warns whenever an
unreached shadow sits right beside one of the surface's edges
(`/lab/scan/<id>/unreached.png`).

**Check the alignment** (steps 1 and 2: *Check alignment of all surfaces* with nothing
selected, or *Check alignment* in a surface's inspector). Each surface's outline
goes up on its projector as a thin line over plain grey, and the camera photographs the wall
with the lines and without. For every side lumap finds the object's real edge in the grey photo
and measures, sample by sample along the side, how far the line landed from it in camera
pixels (+ is outside the object). A straight side gives an offset at each end, so a line that
landed slanted is straightened and not only moved; a curved outline (a mask of many points, a
Bezier mesh's edge) is measured point by point. The *Alignment check* sheet shows the photo
with every side drawn on it: signal within the tolerance (1 camera pixel), the live colour
when off, grey when not measured, each labelled with its offset, and a list of every side with
its offset or why it was not measured: along the projector's own frame, outside what the scan
saw, too short, no edge found, no line seen, or over-exposed (dim the room or the grey). Those
sides are never counted as aligned. *Apply corrections* moves the corners (or the mask points,
or the mesh's edge) by what was measured, carried into projector pixels by the scan, as one
undo step; *Check again* measures afresh; *Apply and check until aligned* repeats both until
every side is within the tolerance, three rounds at most. Outlines that share an edge are
photographed separately. It needs the projectors' windows open, a room scan and the camera, and
waits while a show is running.

**See the focus & room realism** (steps 2 to 4, the canvas toolbar). A projector is sharp at one distance:
a box close to the lens, or a lamp well in front of the wall, gets a softer picture than the
wall, and the scan measures how soft. *Focus map* lays that over the canvas: clear where the
picture is sharp, tinted in signal where it is soft (no fine text or thin lines), in the live
colour where it is blurred (broad looks only: colour, light, big shapes), and grey where the
scan read nothing (unknown, not sharp). A key in the corner gives the bands in projector
pixels of blur (sharp under about 5 px, soft to about 24, blurred beyond), and the pointer
reads the blur under it ("12 px blur: soft: no fine text"). *Simulate room optics* (in
*Overlays*, off until you turn it on) draws the canvas, stage view, and *Whole room* view the
way the room really shows them: blurred by the scan's focus, dimmed where objects cast shadows
or block the beam, and lifted slightly by room light washout so you see shadows and readability
gaps before going live. While it is on, a pill on the canvas says so. It is a preview only: the
projectors themselves always stay sharp, and toggling it off shows the clean unshaded scene.

**Room content** (step 3, Library ▸ Room). Trace the room, Letters, Shadow fill, Shadow
monsters, Snow that settles, Bouncing light, Marble run; Paint with light (a phone torch, laser
or glow stick), Paint with your hand (pinch to draw, open hand to stop, fist to
clear) and the Camera itself. The content panel sets effect, tint and speed, or brush, colour,
width and fade; *Clear the paint* (or `/paint/<id>/clear`). Below *Design on the room*,
*Room features* lists detected ledges, lips, corners and keep-dark clutter areas from ready
scans (`/lab/scan/<id>/features.json`) with *Put light here* to frame a ledge right away.
A room effect's source also carries four settings, in the project file and live as
`/source/<id>/intensity` (0 to 1, 0.75 when not given), `/source/<id>/audio_react` (how far
the music moves it, 0 to 1, 0.5 when not given), `/source/<id>/respect_clutter` (stay off the
scan's keep-dark clutter, on when not given) and `/source/<id>/camera_react` (let the live
camera add to an effect that works without it, off when not given). They are there for the
effects that read them; the seven above draw the same whatever they say. A controller's value
for one projector's share of a whole-room effect (its speed, its words or any of these) moves
every projector's share.

**Design on the room** (step 3, Library ▸ Design on the room). A *room view* lays content over
the camera's picture of the whole room instead of one projector's pixels: pick the content in
*Room view of* and press *Lay over the room*. Every projector with a scan gets a surface that
shows its share, warped through its scan's camera-to-projector map, so one picture runs across
every surface and every projector, the joins where the camera sees them. Content for a room view
is laid out in camera space: an image the size of the camera's picture (`<show>.scan/<projector>/camera.png`
is a good thing to paint over) lands on the room where the camera saw it. A surface that shows a
room view draws through the scan and ignores its own corners; its opacity, level, blend mode,
masks (in camera space) and layer order still apply. Where the room steps back (the edge of
anything standing in front of the wall) the cells of the warp that straddle a jump of more than
about 14 camera pixels are left out, so content does not smear across the step; the content
panel says how many cells each projector draws and leaves out. Patches the scan could not read
(gloss, blur, a clipped highlight, a shadow) are filled from the readings around them, up to
about 80 camera pixels across, so content runs over them instead of leaving black squares; a
fill never reaches across a step, and the surfaces the scan finds are fitted to real readings
only. Wall the camera never saw at all (behind something standing in front of it, or in the
projector's own shadow) is not guessed at: a room view leaves it dark. A projector without a scan shows nothing of a room view. *Edges of the room* is content made for it: the room's edges found in
the scan's photo with the projector dark (`black.png`), with a soft light running along them;
its panel sets which projector's scan, the line colour and the speed of the light
(`/source/<id>/speed`, `0` holds it still). In a project file:

```toml
[[sources]]
id = "edges"
kind = "room_edges"
projector = "left"   # the projector whose scan photo the edges come from
color = [0.84, 1.0, 0.25, 1.0]
speed = 1.0

[[sources]]
id = "room-edges"
kind = "room_view"
content = "edges"    # any source but another room view
```

`lumap render` reads the scans named by each output's `scan` and draws room views the same way.

**The camera as content.** The *Camera* tile puts the live picture on a surface: the picture
of the show's camera, the one chosen in Setup ▸ Camera (the first camera when none is chosen),
and it follows when you choose another. A show that
uses it opens at once, however long the camera takes to answer: the surface is black until the
first picture arrives, never the magenta of content that is missing. If the camera will not
start, or drops out during the show (a phone that locks, a cable pulled, the Wi-Fi gone), the
surface keeps the last picture it had and lumap tries the camera again in the background, after
2, 4 and then every 8 seconds: the picture is back by itself within about eight seconds of the
camera's return, with nothing to click. The content panel says when the camera is starting and
why it is away. Adding or changing other content does not restart a camera that is running.

**Zones and gestures** (step 4, Show ▸ Camera). Drag across the camera picture to draw a zone;
its meter shows motion or presence. Type an address in the MIDI card's *Learn address* (for
example `/cue/go`), press *Learn as button* (or fader, or switch) and move in the zone or make a
gesture (pinch, open hand, fist, swipe left or right, thumbs up, point). Forget a mapping from
the list. The card's picture and meters run the camera only while they are in view: scrolled
away, or on another step, they cost nothing. A zone or gesture that is mapped to something is
watched all the time, in show mode too.

**Before going live** the check adds a camera line: *Check with the camera* tests that each
projector is still where it was scanned; *Re-align* moves every surface of a bumped projector to
follow it; if the camera itself moved, *Scan again*.

### Record the show

*Record the show* on the Show step (or `R`, `/record/start`, the phone remote's button) films
the wall through the show's camera into a video file: H.264, 30 pictures a second, the camera's
own size up to 1920x1080, **with the show's music** (AAC) when music played. *Record every show*, there and in Settings, starts a
recording when the show goes live and ends it when the show does; the check before going live
then holds the camera open and says whether it is ready. While it records, a **REC** pill with
the running time is in the top bar and on the show-mode screen.

- **Only where the projectors show.** With a scan, the film is cut to the part of the
  camera's picture where the projectors show: around the visible surfaces as the scan places
  them in the camera's view (the projectors' light alone when no surface is mapped, which
  also takes in what spills onto the floor), with a little room round it, at the camera
  picture's own shape (a 16:9 camera gives a 16:9 film, never stretched); it follows the
  camera when the camera has moved since the scan. Without a scan, or when the projection
  fills the picture anyway, the whole picture is recorded. For a recording made before this,
  `lumap crop-recording "<video>" <show>.lumap.toml` writes `<name> - cropped.mp4` beside it,
  cut the same way, and leaves the recording as it was.
- **Where the files go.** `recordings` beside the show file, named `<show> - take 01.mp4`,
  `take 02` and so on. A show that is not saved yet records to `lumap` in your Videos folder.
  *Recordings folder* in Settings chooses another place for every show.
- **The camera is the one the show uses.** Scans, camera content and the recording share one
  picture; a recording never opens the camera a second time. The film starts with the first
  picture of the room: while a phone is still connecting the pill says *waiting for the camera*.
  If the camera drops out or a phone locks itself, the film runs on with the last picture (or
  the phone's own sign) until the camera is back, and the result says for how long there was no
  picture.
- **A camera that runs behind.** What a phone shows is what the wall showed a moment ago, so
  after you stop, the recording goes on for the lag the last scan measured and a second more
  (two and a half seconds when it was never measured, ten at most). The end of the show is in
  the film.
- **The music is added when the recording stops.** The camera films without sound. While it
  records, lumap notes when the show's music starts, stops and moves, and when the film is
  written it lays the same songs under the pictures from their own files, in the order and
  with the crossfades the show played, silent where nothing played. The pictures are not
  encoded again. Sound and picture agree: the music sits as late in the film as the camera's
  pictures are (the lag the last scan measured). The pill says *adding the music* meanwhile;
  for a long show that takes some seconds. The file gets its sound under the same name only
  once the new file is complete. If the music cannot be added (a song file that has gone, a
  full disk), the silent video is kept and the result says why. A recording made while no
  music played is left exactly as it was filmed. Only the show's own music is recorded, not
  the room.
- **It cannot hurt the show.** The film is written by a thread of its own. When the computer is
  too busy to keep up, pictures are left out of the film and the result says how much is
  missing; the show is not slowed.
- **Disks.** A recording does not start with less than 500 MB free, warns under 2 GB and stops
  itself before the disk is full. If its folder stops taking the file (disk full, drive pulled,
  a 4 GB limit), it goes on once in your Videos folder and says where.
- **Whatever happens, the file plays.** While it records the file is `... .recording.mp4`, and
  it plays as it is after a crash, a power cut or a forced quit, up to its last two seconds.
  The next recording in that folder finishes such leftovers into ordinary `.mp4` files.
  Closing lumap while it records waits for the file, for up to fifteen seconds, and for the
  music to be added, for up to two minutes; after that the video stays silent.
- A recording started by hand runs until you stop it, also after the show ends. Opening or
  starting another show ends it. Updates never install while one is being written.
- It needs ffmpeg (the Windows installer brings it; see *Where ffmpeg comes from*). lumap uses
  the first H.264 encoder that ffmpeg has and that works on this computer, and MPEG-4 when
  there is none.

### Power & Energy Saver

*Settings ▸ Power & Energy Saver* reduces laptop battery drain and dims controller LEDs without interrupting live projection:

- **Mode**: *Auto* enables energy saving when Windows reports Battery/Energy Saver active, when the laptop is unplugged below the configured laptop threshold (default `25 %`), or when a connected DualShock/DualSense controller drops below its battery threshold (default `20 %`). *Always on* forces energy saving immediately; *Off* disables all automatic throttling and lightbar dimming.
- **Controller lightbar dimming**: dims connected controller lightbars while power saver is active (down to 35 % below threshold, or 15 % at critical charge under 10 %), while keeping Show Mode and Room Lamp cues full strength unless overridden.
- **Idle editor throttling**: while editing outside Show Mode, caps idle preview updates to 30 fps, lowers preview texture resolution, and pauses room focus/shadow preview simulation; Show Mode and projector outputs always run at full resolution and rate.

## 9. The lab

`lumap --lab` (port 7414, or `--lab-port`) serves a local automation API for driving lumap from
scripts on real hardware: change the show, put patterns on projectors, take camera photos and
screenshots, click through the interface by label, run scans. It listens on 127.0.0.1 only and
needs the token in `%LOCALAPPDATA%\lumap\lab\session.json`. See [lab.md](lab.md).

## 10. Keyboard

| Key | Action |
|---|---|
| Drag handle / Shift+drag | Move a point / the whole surface or mask |
| Arrows (+Shift, +Alt) | Nudge 1 px (×10, ×0.1) |
| Scroll, middle-drag, `0` | Zoom, pan, fit |
| `G` / `S` | Grid / snapping |
| `L`, Ctrl+D, Delete | Lock, duplicate, delete |
| Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | Undo / redo (a drag is one step) |
| Ctrl+K | Command palette (jump to any step, card, surface, cue, overlay, or action) |
| Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+Shift+S | New / open / save / save as |
| `I` | Identify outputs |
| `T` | Stage view |
| `Alt+[` / `Alt+]` | Blend gamma of the shown output |
| `B` | Blackout |
| `A` | The ambient scene now, or away |
| `R` | Record the show through the camera; in show mode, twice within two seconds to stop |
| `Space` | GO |
| `F10`, Escape Escape | Check the show and go live (`F10` again goes live); leave show mode |
| `?` | This list, in the app |

While a text field has the keyboard, keys go to the field (Backspace, Delete, arrows, Ctrl+Z);
only Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N and `F10` still act.
