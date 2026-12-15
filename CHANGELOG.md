# Changelog

All notable changes to lumap, a REX Technologies product, are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- The phone remote's QR code opens an `https` page, so *Hold to talk* and the light sensor can work on a phone. The phone warns once about the certificate lumap made itself; the plain link stands under the QR code for a phone that will not go past that, and is what the QR code shows when the secure address cannot open.
- *Mix in linear light*, a switch in a projector's *Colour & white balance* (`/output/<id>/linear_light`): layers add up the way light does, so a crossfade does not dip and soft edges and added layers keep their colour. It is off until you switch it on, because see-through layers come out brighter. Not yet judged on a real wall.

- Any number of controllers can stand in the room as lamps while any number of others are played with. *Use as a lamp* on a controller's card makes it one, *Play with it* picks it up again, and *Locate all lamps* lights one at a time and finds each with the camera. Every lamp has its own place, colour, brightness and buzz, and the room effects, the arcs and the Simulated Wall follow them all. A show with one lamp opens with it where it stood.
- A card for every controller: its light, its name, player or lamp, battery, and whether it is located. Press a button on one and its card lights up; click the name to give it one of its own ("Shelf"), which stays with the controller. One that is switched off is listed under *Not here now* with the part it comes back to.
- *Place it by hand*: a lamp with no light lumap can reach (an Xbox controller), or that the camera does not see, is put where you click on the wall picture.
- A lamp that was carried off or tipped over says so and offers *Locate again*; one with a low battery says so before it goes out.
- Xbox controllers that may have changed places are asked about on their cards (*Is this still Shelf?*), since Windows does not say which is which.
- A built-in game waits for a player whose controller ran flat or went out of reach: it holds still, says who is missing on the wall, and goes on three seconds after they are back, or without them (*Play without Pad 2*, Cross held for a second on another controller, or after five seconds in a show).
- `/game/lamp/<number>/rgb`, `/brightness`, `/rumble` and `/follow` set one lamp over OSC, `stage.json` lists every lamp, and `POST /lab/locate_controller` takes `{"pad": "<name>"}`.

### Changed

- There is a player seat for every controller, where there were four; each player's light shows the colour of their seat while lamps light the room.
- PlayStation controllers past the fourth keep their own light and rumble, reached directly.
- The whole-room view and the companion's view of the wall take the projectors' pictures from the graphics card instead of drawing them again on the processor.
- A projector's picture is drawn once however many places show it: the canvas, the stage and the monitors use what its window already drew, and a still scene is not drawn or blurred again at all.
- Pictures, masks and effects nothing shows any more leave the graphics card after about twenty seconds, so a long session no longer fills its memory.

### Fixed

- A player's controller glows in the colour they have on the wall; Player 1 and Player 2 had other colours in their hands than on the wall.
- A player whose Xbox controller drops out keeps the seat for 20 seconds, and for as long as a built-in game runs; before, the next player took it at once.
- Player 2's place in a built-in game goes to the next controller in line when seat 2 is empty; before, a third player played nothing.
- A hit felt by Player 2 no longer cuts off a haptic clip that is playing.
- A built-in game keeps hearing the controllers on every page, and nothing goes on being steered by a controller that nobody reads any more.
- A controller that DS4Windows shows a second time as an Xbox one, or that is on a cable and on Bluetooth at once, is one controller in the list.
- A controller standing in the room as a lamp never takes a player's seat, also with no player left.
- The lights of every controller come back after locating is cancelled or fails, and when lumap closes meanwhile.
- Opening another show no longer forgets where each controller's sticks rest.
- Sentences in the scan results no longer have a wide gap in the middle.
- Words the companion speaks can no longer run as a command on the computer. They were pasted into a script in which curly quotes count as real ones, and a phone link, a program on the network or an AI's answer could send them; a sentence with a curly apostrophe also went unspoken. They are now handed over as data only.
- A guest's link to the phone remote can no longer be used to guess the PIN of the full remote without limit.
- With *Keep the room running (start with Windows)* the room's clock runs: the scenes, sunset and timed automations stayed at the hour the computer started.
- Movement on the wall is smoother: lumap waited a sixtieth of a second after each picture's work instead of counting from its start, so a show with 10 ms of work ran at 38 pictures a second and no show ever reached 60. The wall also keeps its pace while the editor is minimised.
- *Look through it* shows the picture right under its button and scrolls to it, where it used to open further down, out of sight.
- The *Camera* row in the Rig panel keeps its label on one line beside a camera with a long name.
- The log no longer repeats a frozen camera on every frame, never holds a camera's name (on a phone, often a person's), and does not call a phone that is still connecting an error.
- A haptic clip saved with the show plays by name from a game or OSC (`/game/rumble clip:<name>`); before, only the presets did.
- A request the phone remote refuses from another page no longer writes the link's token to the log.
- The exported companion SDK and MCP files point at the server's address; they had the link's token in the middle of it.
- A projector window fills its display again. It was never sent full screen (since 2026-12-12), so on a laptop scaled to 125 % it sat a fifth too low, with the desktop showing above it and the taskbar over it. A window that does not take full screen is now asked again. While one still falls short, the status pill and the stage view say it is not full screen instead of calling it live full screen.
- A show or ambient room with a room widget in it (moon and sun, breath pacer, timer, any of them) can be opened again. lumap wrote the widget's source with two `kind` keys, which no reader accepts, so the saved show and its autosave were refused. Files already written that way open too.
- A controller that goes away can no longer freeze lumap. Rumble and light bar commands went to the controller helper from the frame loop, which waited for ever once the helper stopped reading; they now go through a thread of their own.
- When lumap does freeze, the log says so and names the step of the frame it was in ("lumap has stopped answering"); when it comes back it says how long it was held and which content has been slowest to draw.
- The Now Playing and System HUD helpers end when lumap is ended from outside (Task Manager, a crash) instead of running on.
- A Wi-Fi action camera now shows its picture. lumap spoke a guessed protocol to it ("The camera did not start: lumap keeps trying", the log said `RTSP 404 Not Found`); it now speaks the one measured on the camera: streaming is asked for on the control channel first (with requests the camera understands, and the channel held open), the stream is `/?action=stream` with its video track at `/track0`, replies with a body are read whole, and the picture is read as it comes, bare RTP down the same connection, each picture a whole JPEG.
- An action camera's stream is opened once and never closed, because the camera gives one each time it is switched on: closing the Rig panel, a camera restarted for sending black, or a scan ending no longer costs the picture. Once the stream has ended the card says to take the camera's battery out and put it back, and lumap leaves the camera alone until it has been away and come back.
- A camera card under *Look through* says why its camera did not start (not on its Wi-Fi, held by another app, which step it refused), not only that it did not.
- *Action camera Wi-Fi* no longer calls an adapter that is already on the camera's network "dedicated" and offers to join it again: it says it is joined, what is out of reach meanwhile, and offers the camera to add.
- A recording whose disk stopped answering and was ended by force no longer reports "the recorder stopped unexpectedly" with no film when the writer finished at the same moment: its film is listed.

## [0.14.0] - 2026-12-14

### Added

- `cargo xtask check-docs` reports, with file and line, any interface name in italic or bold in the docs or the site that no longer exists in the code, keyboard tables that disagree with the app's cheat sheet, and the old step names.
- `docs/STYLE.md` (how to write a lumap docs page) and `docs/glossary.md` (61 terms, one word per thing).
- `docs/troubleshooting.md`, organised by what you see, with the exact messages lumap shows and how to get help, and `docs/requirements.md` (no measured performance numbers yet).
- Each controller card has its own "Centre" button that measures that pad's stick rest while the others keep playing. It shows the rest it keeps, and "Forget centre" drops a bad one, such as a rest another pad left on its slot.
- A DualSense or DualShock 4 with no DS4Windows, on the cable or Bluetooth, is its own controller with sticks, buttons, battery and rumble. With several Sony pads, each gets its own light bar. Not yet tried on a real pad.
- The haptic clip studio edits keyframes (add, drag, delete, ease) and saves clips by name with the show.
- Controllers report their gyro and accelerometer. A new "Controller shaken" rule trigger fires when the show remote is shaken, and "Tilt the controller to steer" (`/game/tilt`) lets tilting a pad steer the game. Xbox pads say they have no motion sensors.
- Go live checks what each scanned projector shows against its scan (light spilling into a blend's soft edge, into gaps, onto pale paint, or thin lines out of focus).
- The renderer can turn off the projector's light where a side camera sees somebody in the beam (eye-safe beam dimming), the GPU and the reference renderer alike. Nothing switches it on yet: the camera toggle comes next.
- Room Breaker's difficulty (Chill, Normal, Arcade) can be picked from the phone remote's Game page, and every phone shows the current one; game-pad and guest links may change it, and no other game setting.
- The phone remote can serve itself over https as well, through a certificate lumap makes on this machine for its own addresses (the key never leaves it). The app does not open that door yet, so phones still see plain http until the QR link follows.
- A 'Move the looks with music from other apps' switch on the Music card: audio-reactive looks follow Spotify or a browser through the computer's sound meter even with no Now Playing widget on the wall (`/music/outside`).
- A 'Flash on tile alerts' switch for the room lamp (`/lightbar/tile_alert`), so a Status tile like 'Lamp: On' no longer has to flash the lamp every time a light is switched on.
- With extra cameras on, the camera-moved notice says what moved: the projector shifted, the main or a side camera was bumped, or only the daylight changed.
- While the ambient scene is up, lumap checks each scanned projector every few minutes (a short white, then black): a small slide moves the surfaces back onto the room by itself, and a big one stops the pieces it carried and asks to Re-fit, Redesign or Ignore. Not yet tried on a real rig.
- Design's Library now offers every room widget: Audio scope, Habit grid, Day agenda, System HUD, Status tiles, Breath pacer and Kinetic lyrics join the other live widgets.
- Plasma, Disco floor and Laser lissajous move with the music as soon as they are placed, and their Library tiles carry a small note that says so.
- Other cameras can film each take next to the show's camera, each into its own `<show> - take NN - <camera>.mp4`. An optional half-second projector flash at the start of a take, never while a show is running, lines their films up.
- An action camera's own 1080p clip can be pulled off its SD card next to the last take ("Pull 1080p SD card clip"). It runs in the background and is lined up by the flash. Proven only against a fake camera so far.
- The beat cut cuts across a take's cameras. Each camera's pieces are trimmed at the bar plus that camera's flash offset, and the takes browser shows each camera's offset, or "no flash found", next to its Wide tick.
- Light Chase, a second built-in room game: chase a light across your mapped surfaces while the controller buzzes harder as you close in; a second pad races you. Pick it from the Game Mode card, the command palette, or the phone remote.
- Game sounds can play on the controller's own speaker (Game Mode card, Game sounds: Controller (USB only)); the pad must be plugged in by USB.
- The room effect's Tint, paint's Colour and the room edges' Line colour have the colour right-click menu: Reset colour (back to white, one undo step) and Copy colour's OSC paths.

### Changed

- The platforms table no longer says forty-five built-in looks; `cargo xtask check-docs` now also checks the counts in `docs/platforms.json`.
- The site's FAQ opens on newcomer questions, and the docs page's troubleshooting block covers the five most common operator problems.
- A wide-angle camera's bend is taken out before the wall and Square to object fit their planes; a glare spot a second camera saw clean is no longer listed as a scan trouble.
- Audio-reactive looks and the Audio scope now flash on a listened song's own beats, the same beats the room effects use, instead of guessing from the level meter.
- A widget shows a photo or file the moment it has been read, rather than at its next redraw.
- Room Breaker now plays behind a shared room-game interface; the arcade banner and Game Mode card show whichever built-in game is running.
- The Unity starter's example stage.json is version 2 (roles, flat corners, masks, controller, room features).
- Suggest blends in Rig's right panel is greyed out until two projectors are placed, and says why.

### Fixed

- The manual's Keyboard section and the site's shortcut table now list every key the app's own list has, grouped as the app groups them. Pages that still sent you to the Setup, Map, Content or Show step now name the workspace and card.
- The ambient guide, the weather widget's hover text and its code comment now say exactly what is sent: the place's name to Open-Meteo's geocoding service, then the coordinates (three decimals) to its forecast service.
- The ambient guide uses the app's labels (Digits, Oscilloscope ribbon, Box 4-4-4-4, Coherent 5.5-5.5) and says which pieces a style pack restyles.
- The AI companion's view outlines a blocked surface by its own shape, so a tilted or curved surface no longer marks the bare wall around it as off-limits.
- Painting with light no longer breaks the line where you paint over your own paint: the pen reads the paint's own canvas and carries on across places the projector's white blinds the camera.
- Trimming a phone's black bars no longer throws the scan away, and a scan keeps its second camera's view after a close-up, a shift or a turn.
- An MCP client's `lumap_preview` waiting on a busy editor no longer holds up the phone remote: phones, the live connection and the companion API keep being answered while it waits.
- Over plain http the phone remote no longer shows a Hold to talk button that cannot hear; where lumap also serves the secure page, the Ask tab offers it instead.
- The room lamp's Paced breath follows a Breath pacer only while it is really on the wall (the ambient scene up, within the piece's hours), and says under the chip whether it follows the pacer or its own 5.5 s breath.
- Retry camera in Pre-Flight opens afresh the camera actually in use, even when no camera was picked, so a frozen phone webcam comes back without unplugging it or restarting lumap.
- A Main-role Wi-Fi action camera keeps its adapter binding, so on a computer with two Wi-Fi adapters its stream and keep-alive go out of the right one.
- A calendar file with an absurd number in it (a duration of billions of weeks, a repeat every 9 quintillion years) no longer crashes or confuses the Day agenda; the bad line is ignored.
- `lumap render` waits for a Photo frame's photos and for To-do, Day agenda and lyrics files before it draws, instead of drawing the widget's placeholder.
- A camera or show name containing a tab, a line break or a Windows device name (CON, NUL, COM1...) no longer stops a multi-camera take's file from opening.
- The Unity Built-in baked warp shader reads the 16-bit warp at full precision on low-precision GPUs.
- Every colour picker's copy button now shows a small clipboard instead of an empty box.
- A Stage dock card can be picked up by its lower edge: the card row's scroll bar sits under the cards instead of over them.
- Removing one of Mote's waypoints or resetting its path no longer leaves its leaps on the wrong stretch: it keeps leaping between ledges, not along them.
- The top bar's controls no longer draw over the workspace tabs. Master, Ambient sound, Ctrl+K and the rest appear only when there is really room left for them, where a recording pill, Push to wall or a long projector name used to push them onto Interactive and Perform.

## [0.13.0] - 2026-12-14

### Added

- Every extra camera has its own Rotate, Mirror, live picture and measured lag in Setup. Scans with several cameras pace each camera by its own measured lag, take the median of several frames, and turn careful together; Pre-Flight wakes the extra cameras.
- *Place by light* lights the main camera's blind spots and judges the new camera from a real check. Walkaround refuses a photo from the same spot, scans from a new spot, fuses the spots and saves them with the show.
- Action camera Wi-Fi in Setup and the Studio lists adapters and cameras and joins only on a click, after saying what it cuts off.
- **Unified Room Calibration Studio & Scan Isolation (Phase 4)**:
  - Unified `optical_scan_active()` isolation gating across scan patterns, outline alignment, controller beacon scans, glare checks, and close-up checks — suspending heavy panel trees, ambient light syncing, background sources, vision workers, companion updates, and 30fps caps during optical capture.
  - Added Step 0 Async Camera Pre-Flight checks (`Room Calibration Studio` modal with `Quick Scan` and `Verify & Refine` tracks), plain-English camera error recovery (`Busy by Zoom/OBS`, `Frozen USB`, `Wi-Fi offline` + Retry / Switch Cam / Manual 4-corner pin), and a 15-second warm-camera grace window (`camera_warm_until`) across Setup -> Scan transitions.
  - Consolidated duplicate surface/projector verification controls into `Room Calibration Studio` (`Quick Scan` skips automatic closeups by default via `scan_closeups = false`, with explicit `"Sharpen unsure spots"` opt-in and collapsible raw diagnostics).
- **Offline Simulated Wall Mini-Window (GPU Optical Compositor & Dual-Mode PiP)**:
  - Added `WallSimGpu` + `wall_sim.wgsl` 60 FPS compositor blending up to 4 `FocusBlur`-filtered projector outputs onto real scanned room photos (`camera_preview`) with albedo recovery, cast shadows, `MeasuredFromScan` vs custom `Dark-Light` slider, interactive Split Wipe comparison, and Virtual Controller lightbar spill.
  - Added dual-mode host (`EmbeddedPip` floating over canvas + `DetachedViewport` native OS window), Top Bar `"Wall Sim"` toggle, `Ctrl+Shift+M` shortcut everywhere (Editor, Game Mode, Show Mode), unplugged-projector auto-prompt bar, Show Mode `"Wall Sim"` button, Command Palette actions, offline `Room Breaker` auto-launch, and `sim_touch_mode` shadow/spot pointer injection into `room::Runtime`.
- **Perform Console & LIVE LOCK (Phase 7)**: going live keeps the Perform console under a `LIVE LOCK` bar instead of a separate show-mode screen: a safety bus (`GO` with a GO guard `/show/go_guard`, `Back` `/cue/back`, `Stop all`, countdown with `Cancel countdown`/`GO NOW`, fade bar, `Panic blackout`, `Master`, `Music level` `/music/volume`, stereo VU, projector monitors, camera/MIDI/OSC/remote/sound/power health and the last controller activity), the locked cue list with autoshow `Hit`/`Fall` cues folded under their scene, and a fixed right console (ambient, playlist, phone remote).
- **Go-live check & MIDI Learn v2**: `F10` opens the same check as `Go live` (pressed again: go live), and the check now catches blackout, master at 0, missing media, ambient sound without a player, OSC/MIDI trouble, Eco and failed cameras. MIDI ports list themselves with one-click `Connect`; `Learn target` presets, `Fader from`/`Fader to` ranges, per-control range edits and a per-control `Forget`.

### Changed

- **The to-do list knows more by itself.** `scripts/todo.py` reads the list from `origin/main`
  (`sync` fetches it) instead of a local `main` that went stale, so finished tasks stop showing
  as open. A claim ends by itself once its branch is merged or gone, `prune` drops the ones left
  behind, and a task that another unmerged branch already deletes shows as `being finished on
  <branch>`, which is how work in the cloud or on another machine is seen. `list` says what a
  task waits for and counts each state, `list --mine` shows what you hold, a new `later` status
  parks a task that `next` must not hand out, `set` changes a priority, status, area or title,
  `note` leaves a dated line on a task, and `check` refuses near-twin areas.
- **Walkaround says where to walk**: the next photo spot is given as walking directions (`Walk about 2 big steps to your left, aim the camera at the wall, then take the next photo`), and the room map draws the wall, rings the last photo spot and explains every mark in its legend.
- **Scan results point at what they name**: found areas can be renamed in the list (the name becomes the surface's id), hovering or clicking a row rings it on the picture, trouble spots are counted in plain words (`2 too bright, 1 blurry`) with what to do about each, the cut-off edge is drawn, and the adjust step has a legend for its marks.
- **Stage view & Wall Sim clarity**: each display on the Stage says which projector a click puts there, overlaps are labelled with their size (`Overlap 384x1080 px`), and the unplaced dock scrolls and accepts drags onto a display. Wall Sim's toggles have tooltips, `Lamp` is `Controller glow` and `Optics` is `Blur and shadows`, an `Options` button holds the presets that were right-click only, the touch simulator is off in Wipe, both wipe directions carry `BARE WALL` / `PROJECTED`, and the resize grip shows a resize cursor.
- **Projector inspector clarity**: the calibration chips and the `Test pattern` menu are one `Test pattern` picker (with `Show it on the wall` when the projector's window is closed), `Edge blending` folds away and hides `Suggest blends` for a single projector, the blend graph has a legend and a plain caption, `Reset colour` is `Reset white balance`, the `Gamma match` tooltip and the manual name `Alt+[` / `Alt+]`, and glare results read in plain English.
- `Stop fade` and `Stop show` are one `Stop all`.
- **Phone Remote: live sync, links per role & a complete Ask tab**:
  - Replaced the 500/800 ms polling with one event stream (`GET /api/v1/events`: `state`, then `patch`, `ask`, `ping`) and a slim `/api/state`; the page reconnects by itself behind a slim *Reconnecting...* pill, holds no connection while hidden, says when a request failed, throttles sliders (60 ms, last value always sent), sends the lamp colour as one `/lightbar/rgb`, and wants **Hold to Blackout** held for 600 ms on a thumb bar that follows the tab.
  - Added a token and QR link per role (*Full*, *Show operator*, *Room*, *Guest*, *Game pad*) enforced by the server, *Copy remote URL*, and a *Remote network* picker that avoids VPN/WSL/virtual adapters; the Ask tab gained Stop, Undo, Enter-to-send, quick questions, a spinner, a budget bar, the live-show notice, a camera-photo warning and recovery after a restart. Wake Lock, *Hold to talk* and the light sensor need HTTPS, so they are inactive over plain-HTTP Wi-Fi for now.
- **Map toolbar**: one *View* switcher (the room and its cameras are listed once a scan exists), *+ Add* and *Tools* menus, *Hands* only under *Edit on the wall*, and the simulation pill, tool strips and found areas docked in one corner so nothing overlaps; the room simulation is called *Simulate room optics* everywhere.
- **Surface inspector**: Opacity, Level and Feather read in percent with tooltips; one *Check alignment*; a *Fit to scan* menu (*Snap to edges*, *Make level*, *Square to the object*); the curve grid sits beside *Make it curved*; Precise rows are named by corner with X and Y; Crop dims what it leaves out and has *Reset crop*; a mask is switched between *Cut-out* and *Window*; Pins has an empty state; the action bar is *Lock*, *Duplicate*, *Curve*, *More*, *Delete*.
- **True-Black Looks, Surface-Shaped Rendering & Seamless Loops**:
  - Procedural looks and all photo scenes now throw `0` RGB where nothing is lit (zeroed background floors, soft edge vignette, `< 0.02` dark-floor crush), with one-pixel smoothstep edges and ordered dithering; `Water` is ripple rings on dark water, `Fire` is blackbody, `Aurora` is dual-hue, and a new tapered `Candle` generator backs the Candlelight look.
  - Generators and `TestPattern::Grid` render at the shape of the surface that shows them (the grid's circle is round at 16:9) and portrait photo scenes keep their native aspect; loop seams are closed on `Scan`, `Blocks`, `NeonSubway`, `Waterfall`, `LilacChaser`, `CafeWall` and the other audited scenes; `Strobe` defaults to 2.5 flashes a second with a validator and inspector warning above 3.
- A MIDI controller that is pulled out and plugged in again is opened again by itself, in a live show too, and the status line says so; one disconnected by hand stays closed.

- Room fields: each scan's room-wide geometry (distance and direction to the nearest real edge, relief, depth steps, cast shadows with their rims, a feathered keep-dark field round clutter, light and dark wall, projector sharpness, and the ledges, lips, corners and peaks) is worked out once and shared by every room effect on that projector.
- Live signals: every room effect is handed the controller's place and light-bar colour, trigger presses, the sound's level, beat, bar energy and tempo, and the Simulated Wall's pointer each frame.

- Right-click menus on the Map canvas and the Stage. A surface offers the Layers menu plus Zoom to this surface, Bend into a curve / Back to four corners, Match source aspect, Look closer with the camera, Check alignment on the wall and Copy surface; a corner can be reset, snapped to the room edge or pinned; a cut-out point deleted or the cut-out turned inside out; a pin removed. Empty canvas adds, picks or pastes a surface where you clicked, toggles grid, snap and scan overlays, switches views and fits the view. On the Stage a projector opens or closes its window, identifies itself, goes onto a display, scans, suggests blends and switches on or off for show mode; empty stage adds a projector, makes one per display, or suggests every blend. Each edit is one undo step.

- Generators and solid colours have live colour addresses, `/source/<id>/color/r|g|b|a`, for OSC, MIDI and cues.

- The Ambient workspace has one room switch (On Now, Auto Between Shows, Off), a room canvas where a click picks a piece rather than the surface under it and widgets, looks and sounds are dropped where they go, and an inline piece inspector (visible, blend, backdrop, stacking, sound, a 24-hour day-part strip, layers).
- Atmospheres (Warm room, Desk focus, Calm night, Rainy day) put up a whole scene in one undo step, live or not: a backdrop look, widgets in non-overlapping zones placed where the projector is sharp, a style pack, the room lamp's ambient shade and a built-in soundscape. They, the room switch, the ambient theme and brightness are also on the LIVE LOCK console and Perform.
- Four built-in soundscapes made in code (Hearth, Rain on the window, Night garden, Focus hum); no audio file is shipped or downloaded.
- The ambient scene belongs to the room: it is kept in `ambient-room.toml` and comes back with a new show, a show opened without a scene of its own, and the next start.
- Songs play through the mixer: the show can be paused, resumed and scrubbed with the music following, and a blackout mutes the music.
- The beat is kept with the project: a Beat & energy strip (half, double, Tap BPM), Keep my surface content when the show is made again, and made layers hidden from lists by default.
- Every greyed-out control says why it waits.
- One way into the calibration checks and one controller-locate row; the start page offers three clear paths; live tools say what they do, with protocol names in tooltips and folds.

- Pause show / Resume show and a Show position bar on the safety bus pause and scrub the cues and music together; new OSC addresses `/cue/pause`, `/cue/resume`, `/cue/seek <seconds>`. The Music level, a blackout's mute and a pause reach a playing song, and the VU meters it.
- Setlists: save and open a show playlist as `name.lumap-setlist.toml`, with the shows beside it stored relative. A setlist's countdown to the next show is shown on the projectors, and LIVE LOCK has a Setlist section to play, skip, stop and open setlists.
- The content library drops jargon: Room FX say they cover the full wall; room features have names like "Ledge 2 on left"; source settings show the file's name and offer Open Settings when ffmpeg is missing; Starter mode hides MIDI chips and raw OSC addresses; groups can be renamed from their right-click menu.

- Physics and nature room effects that run from the scan alone: *Cascade and pool* pools water on real ledges and spills it off their ends; *Bioluminescent overgrowth* grows glowing vines out of the projector's blind spots, along the room's edges and away from clutter; *Room wave tank* sends waves that bounce off edges, slow over relief and die in the shadows; *Perching fireflies* settle on ledges and come to flash together. Each answers to intensity, sound, the controller, people and keep-dark clutter, and allocates nothing once running.

- Light and relief room effects that need no camera: *Relief contours* draws contour lines over whatever stands off the wall under a drifting lamp or the controller; *Tesla arcs* throws lightning between the room's corners, ledges and peaks and taps the controller when it strikes it; *Kintsugi* sends waves of molten gold along the room's edges and depth steps; *Shadow portals* makes the rims of cast shadows burn and shed embers. Room effects that read their tuning show Intensity, Audio reactivity, Respect keep-dark clutter and Live camera reaction with MIDI learn, under badges for the scan layers they read; every room effect has a drawn Library tile, and the command palette applies each one.
- Twelve new looks and a Seasonal group: Topo contours, Bauhaus grid, Sun shafts, CRT phosphor, Kinetic moire, Hearth embers, Solar nebula, Ink flow, Laser lissajous, Cherry blossoms, Sky lanterns and Frost crystal (57 looks from 61 generators); the show maker gains Solar nebula, Contour map, Bauhaus and Laser lines scenes.
- Looks that move with the music: a generator with `audio_reactive` (`/source/<id>/audio_reactive`) follows the songs and ambient sounds that play, at most three beats a second.

- Lumap Co-Pilot is native: Claude streams straight into the editor and into `lumap assistant chat` / `fix-scan` (default model `claude-opus-5-5`, key from `ANTHROPIC_API_KEY`, no Python sidecar). Every change is first tried without touching the show and shown as a list and a translucent ghost of the surfaces it touches; nothing happens until you approve it, approved steps wait while you are dragging or typing, and Undo Co-Pilot changes takes back only its own edits. MCP gains `--profile show|studio` with a tool for every command and query; `lab.py` names itself on the Lab pill and gains `post`.
- The Room Lamp card has one Controller Lamp selector (Follow Show, Ambient Glow with Fixed shade or Solar Sun, Light Bridge, Lamp Off) with a priority badge, in place of two overlapping selectors; old shows and every wire load unchanged. The Light Bridge travels between the ambient pieces that are up and animates only once the controller is located in a projector's light, and Solar Sun follows today's sunrise and sunset.

- Right-click menus in Rig and on scan results: a projector's card offers the stage's projector menu plus a name field, a test pattern, the wall checks and Delete this projector; the Camera card turns, mirrors, shows, holds or lends out the camera, refreshes the list and opens the Calibration Studio; an extra camera's row sets what it is for, renames and removes it; a finished scan's picture and found surfaces go to Map, play the reveal, try an effect, sharpen unsure spots, ask Claude and switch the picture's layers.

- Ambient presence and manual override. *Wake on camera motion* on the Ambient card watches the camera lumap already has open: the room is full while someone is there, comes straight up with a greeting when someone walks in, rests to a dim clock when quiet and goes dark when it stays empty. It is debounced, with wake and stay thresholds, and with no camera picture the room is run by hand. Every whole empty minute is sent to the rules, so a *Room empty N min* rule fires once per empty spell. A change by hand (On Now or Off, the brightness, an Atmosphere, `/ambient/...`) starts a *Manual override*: presence and rules leave the scene alone and timed pieces stay at their hour, until *Resume Auto* (`/ambient/resume`) or an empty room for the set time. Settings are at `/ambient/presence/*`, with feedback on `/ambient/presence/state` and `/ambient/override`. See `docs/presence.md`.

- Wall widgets rebuilt. Countdown to a real date, the moon carved to its phase with today's sunrise and sunset, Pomodoro with breaks, rounds, pause and reset, a crossfading photo frame, a daily quote, a ticked to-do list and typed weather with hourly bars. All text fits its box, there is a wide shape, and the Card and Editorial styles draw hairlines instead of grey plates. New widget parameters: `break_minutes`, `paused`, `reset`, `wide`, `photo_seconds`, `target_date`, `path`. Style packs and room light no longer lay boxes on the wall or lift faint edges, and now apply to widgets too. An unchanged widget frame is no longer re-uploaded every frame. Text Rain draws every letter, digit and common mark. The wall toast, pre-show countdown and identify text fit their window. Companion plates are black. OSC and phone notifications reach the wall banner, and there is a "Send test notification" button. Every greyed-out Ambient control says why.

- Right-click any parameter slider or switch (Master, Music level, a surface's Opacity, Level and Visible, a projector's colour and blend, a source's speed, a room effect's tuning) for Reset to default (one undo step), MIDI Learn over the slider's range, Camera Learn (zone / gesture), Clear MIDI / Camera binding and Copy OSC path. Master's menu has Master to 0% (black). The top bar's Blackout has Toggle blackout, Hold wall snapshot and Master to 0%; the output pill has Open all placed windows, Identify all and Stage Layout. Right-clicking a slider no longer moves it.

- Several controllers at once. Every DS4Windows/XInput pad gets its own card under *Controllers and roles*, with a role (Player 1-4, Room lamp, Show remote, Off), *Identify*, deadzone rings and trigger fills. Two DS4Windows pads no longer overwrite each other (DSU slot + MAC), and each XInput slot rumbles on its own. The Room lamp pad feeds the room effects, the light bar, locating and Tesla-arc rumble; the Show remote fires the controller rules; one controller works as before. New haptic clip studio (two-motor curves, pulse rate and duty, presets) and `/game/rumble clip:<name>`. DualSense light bar support. Sticks get only the user's deadzone (no hidden extra 15%). The controller helper is kept for two minutes instead of restarting on every step change. See `docs/controllers.md`.

- The AI companion can change the ambient scene by name, with no camera: `GET`/`POST /api/companion/ambient` (put, remove by piece / what it shows / surface, replace, move, set, show, hide), MCP `companion_ambient` and `companion_ambient_change`, the SDK's `ambient()` / `change_ambient()`, `/lab/act`'s companion `ambient`, and bus commands `ambient_add_piece` ... `ambient_set_piece`, `set_surface_nicknames` and the `ambient` query for the Co-Pilot. Surfaces can have nicknames (*Also called* in the surface inspector); places are found by id, name, nickname, "surface 2" or position ("the wall in front"), and an unclear one is answered with the candidates. The globe and other 3D illusions can be ambient pieces. Each change is one undo step, refused while a show has the room, and allowed by *Let the AI change the ambient scene* in the companion card (on by default).

- Automations now really fire on the sun, schedules, battery, Wi-Fi loss, an empty room, someone coming in, presence changes, music changes and the rig moving; day parts follow the real sun, and battery and empty-room rules fire once at the crossing. *Flash surface* pulses the mapped surface on the projector. Rules can set an Atmosphere, a style pack, one ambient piece, or the room pet's pose. Starter recipes are fitted to the show's surfaces, cues and zones, and rules changed while live are kept in the show file. The Automations card moved to the Ambient workspace as WHEN / AND IF / THEN DO recipe cards, with grouped blueprints, cooldown chips and a one-line Live trace ("Fired 2m ago", "Blocked: After sunset false"). See `docs/automations.md`.

- Notifications take one road wherever they come from: the computer's own, the webhook and phone remote, OSC `/notify`, commands, rules and the test buttons. A computer notification can now fire rules (and so rumble and flash the controller), and a webhook or OSC notification lights the banner and glow. The same notification twice within 8 s shows once, and a flood is held to 6 in 10 s. The wall stays quiet during a show unless the show maps a banner or glow itself, and in a blackout. A computer notification's words go only to the wall and the rules, never to the companion feed. The inspector says whether this computer's notifications are read; so far only Windows reads them.

- Right-click menus across Perform and Interactive: a cue's menu sets a quick fade (cut, 1, 2 or 5 s), turns its follow-on on or off and duplicates it, and the empty cue list captures the live look or makes a show. A song plays from itself, halves or doubles its tempo, listens again, rebuilds the cues, moves and comes off. A setlist show plays from itself, records, moves and comes off. The last recording opens in its folder. A mapped MIDI control presses once, resets its range and is forgotten. A camera zone resets its sensitivity and is deleted. The controller card sets its lamp, finds it with the camera, rumbles and flashes. The AI Companion's face picks or clears a face, shares the camera and exports the SDK.

- Wall widgets polish: status and now-playing text is fitted to its box, and now-playing lays itself out in proportion, with meters beside the header on wide panels. 12-hour clocks are centred, Pulse can go wide, and every clock face drops its faint marks in a bright room. The arcade HUD has a larger, proportional, joined-stroke font. The notice glow keeps time with the show's own banner. Moon & sun uses the Ambient location. Message boards can be rewritten from the phone remote's Show tab. The weather card fetches its forecast from Open-Meteo every half hour when *Allow internet fetch* is on and a *Weather place* is typed (only the place name is sent), and says plainly when it cannot.

- Interactive Arcade launcher (a tile per game, game sound volume) and an Active Play banner over the canvas while Room Breaker runs: score and wave, Launch, Pause/Resume, Restart, Mute SFX and Exit to wall, which gives the wall back through the stage owner. Starting, restarting or resuming the game always lets go of the editor's keyboard focus. Press or drag on the canvas to steer the paddle; on a single game surface the pointer follows that surface's perspective. Going to Design pauses the game and says so on the canvas. Edit-on-the-wall handles leave the projector windows during play. Game sound effects have their own volume and mute, and their temp WAV files are removed when the player closes.

- A *Tell the companion* box in the AI Companion card. What you type goes on the companion event feed (`/api/companion/events`, `/lab/companion/events.json`, MCP `companion_events`) as a `user_message` event saying who answers: a connected AI when something has read the feed in the last 30 s, otherwise the Co-Pilot, which makes ambient-only changes without an approval card while the companion may change the ambient scene and no show is running, asks for everything else, and has the companion say what it did in a speech bubble. Messages are kept in memory only. Place names for the companion and ambient commands also accept scanned room features on a surface ("ledge 2"); a feature on several surfaces comes back with the candidates. The SDK clients gain `messages()`.

- Right-click menus across the Content Library (apply to the selection, the projector or the whole room, add to the ambient scene, inspect settings, make unique, relink, open the folder, remove from the show), the surface's Masks & Pins (switch a shape's kind, duplicate it, reset its feather, delete it; jump to, rename or unpin a pin), ambient pieces on their cards and the room canvas (preview, edit, duplicate, turn on or off, remove), the Room Lamp's Controller Lamp tiles (shade presets, Sync with scene, Test rumble + flash, Extinguish) and automations (try, turn on or off, duplicate, copy the trace line, delete). Every edit is one undo step.

- Content Library: the All view opens on its first category of looks, with *Show every look* for the rest (a search or the Looks filter shows them all). Tile names wrap onto two lines. What *+ Add* makes goes on the selected surfaces, or the status line says to drag it onto one. *Add frame folder...* and *Spout receiver* moved under *+ Add > Advanced*, and Project Media's Spout row under a fold.

- Interactive's right rail is **Wall Residents**: a Creatures card adds Mote and 3D illusions, puts them on a surface and sets them up in place, Mote's waypoints drag on the canvas, *Roam every ledge* walks one patrol over every scanned ledge, and the card warns when Mote's path crosses the companion's keep-out zones. The AI Companion card became the **Companion Studio**, four tabs the canvas selection never changes: *Appearance & Rig* (sprite-sheet or layered animated faces, with Browse for each image), *Presence & Boundaries* (one *Strictness* slider or the Studio thresholds), *Voice & Senses* (Private / Ask first / Open room privacy tiers, the microphone with push to talk and *Talk now*, wake word, mute) and *Connect AI* (run the API and MCP server in place, copy the Claude Desktop or Cursor set-up, the MCP tool list, the SDK). The companion's legibility map follows each surface's true outline instead of its bounding box. MCP gains `companion_avatar`, `companion_avatar_rig`, `companion_vision`, `companion_surfaces` and `companion_dead_zones`, and the SDK export adds `mcp_tools.json`, `avatar_rig_examples.json` and client set-up files.

- Game Mode: **Export Complete Game Kit...** (Interactive, Game Mode, For game developers; or `lumap export-stage <show> --out <dir> --complete`) writes `stage.json` version 2, the template, baked warps for every projector, and starter packs for Unity Built-in, URP and HDRP and for Godot 4. `stage.json` v2 adds flat `corners_flat` that Unity's `JsonUtility` can read, surface masks on the stage, surface roles the show chooses (`[game.surface_roles]`, kept through renames, also used by Room Breaker), the scanned `room_features`, the companion's `safe_map`, and a flat `controller` block; version 1 files still read. The Unity scripts read v2 and reload `stage.json` when it changes, and `LumapVisionOsc` hears the phone gamepad (`/lumap/gamepad/*`). New: `LumapBakedWarpBinder`, a Godot 4 starter, and `docs/game-dev-kit.md`.

- For game developers: a *Found Spout senders* menu, the game feed's size and fps, an *OSC monitor* (in and out, with a warning when the Vision OSC port is lumap's own), and *Auto-sync stage.json*.

- `/game/lightbar` from a game now holds the controller light only while the game runs. It never changes the show's Room Lamp settings or the undo history. `release` / `off` hands the light back; `black` holds it dark.

- Seven room widgets: Audio scope (vinyl platter, radial, oscilloscope, VU meters) moving with the beat bus; Habit grid (twelve weeks of check-ins with streaks); Day agenda (typed events or a `.ics` file, a glowing now needle and NEXT UP); System HUD (CPU, memory, GPU or frame rate, disk or temperature as arcs with half a minute of history, read locally); Status tiles (six badges set from Home Assistant or a shortcut); Breath pacer (box, 4-7-8 and coherent breathing); Kinetic lyrics (`.lrc` lines in time with the song the computer is playing). Every widget gets a brightness cap (`/source/<id>/peak`), and the multi-look ones a mode (`/source/<id>/mode`). The phone remote's server takes `POST /api/widget/tile` and `POST /api/widget/habit`. The inspector gains a widget mode, a brightness cap and *Check in today*.

- Takes and beat cut: the Show step's new *Takes and beat cut* section lists the show's takes in the recording folders and cuts one on the bars of its music. A take recorded with music now keeps a beat map beside it (`<take>.beats.json`). The cut is planned over the show's listened-to bars, with a *Quiet below* threshold, *Leave out quiet bars* for a highlight, and a preview strip of bars, kept stretches and cuts. It is made on a thread by copying pieces with ffmpeg (`-c copy`, no re-encode) and joining them into `<show> - take NN - cut.mp4`, with progress and *Cancel the cut*. Takes that already have their music keep it; silent ones get the songs laid under the cut. Recordings now force a keyframe every second so the copied cuts land within half a second of the bar line. Takes filmed by several cameras list each angle with a Wide tick; lining angles up by the projector flash is still to come.

- Five living-room atmospheres join Warm room, Desk focus, Calm night and Rainy day: *Sunlit loft* (sun shafts by day, a nebula by night on the day's hours, the lamp following the day, a morning breeze with birds), *Vinyl listening room* (ink flow, what is playing, a lamp that glows with the music), *Breath and sanctuary* (a slow nebula, words, a lamp that breathes 5.5 s in and 5.5 s out with an optional faint controller swell at each turn, a tanpura drone), *Studio telemetry* (contours, a pulse clock, a focus timer, devices) and *Fireside and seasons* (hearth embers with blossom, lanterns or frost drifting over them by the season, a candle lamp). Every atmosphere is in the command palette and sets the room lamp's shade, day mode and effect. New room-lamp effects *Music glow* (follows the music, never faster than 3 Hz) and *Paced breath* (`/lightbar/effect audio_pulse|breath_sync`, `/lightbar/breath_rumble`), new soundscapes *Morning wind* and *Tanpura drone*, and gentle rumbles `/game/rumble breath_in|breath_out|milestone`.

- A rule's Atmosphere is now the `apply_atmosphere` bus command (also open to OSC, MCP and the phone): it is refused while a show has the room, exactly like the companion's ambient changes, and while the room is taken over by hand. The refusal shows in the rule's trace and the command log. A rule's atmosphere no longer takes the room over, and a rule with an atmosphere counts as automation that a change by hand holds off.

- Four art clock faces. Words is a word clock: eleven letters by ten with the words of the time lit to the five minutes and a corner dot for each minute past. Split flap puts the hours, minutes and seconds on dim tiles with a hinge that flip over in 180 ms. Sun horizon shows today's arc of daylight for the show's place (worked out offline) with the sun or moon on it and the time underneath. Bauhaus is a Swiss poster: an oversized hour, a hairline cross, a quarter-circle hour wedge, a minute bar and a seconds sweep. Split flap and Bauhaus can go wide. Every face drops its faint marks in a bright room. Clocks now have live addresses: `/source/<id>/face`, `seconds`, `hours24`, `wide`, `glow` and `color/r|g|b|a`. Three new style packs: Horology, Cinema (warm tungsten with no blue) and Synthwave.

- Master and Blackout menus: *Fade master to black* and *Fade master back*, a 3 s ramp on the show clock that stops when the fader is touched.

- The parameter menu (Reset, Copy OSC path, Learn MIDI) on the ambient level, piece opacity, visible and backdrop, layer opacity, and the banner, glow, pet, illusion, status and now-playing sliders; Reset goes to a fresh source's defaults.

- Camera zones: Rename (renames everything tied to the zone, as one undo step) and Test fire. The companion's dead zones get Rename and Delete. A song's menu gets *Listen to this song again*, which keeps what was already heard in the other songs.

- Phone remote: Pause/Resume and a position bar to scrub the show (Full and Show links); the Room tab shows what presence sees, the manual override's line and Resume Auto (Full and Room links).
- The phone remote can rewrite a Message board on the wall (`POST /api/widget/message`; the Show and Full links may, the Room link may not), its style pack menu lists every pack lumap has, and after the first tap the phone's screen stays on, over plain Wi-Fi too.
- While the Co-Pilot waits for approval, the surfaces its step would change are drawn as a translucent ghost in place on the Map canvas and the Stage view: signal for added or changed, live for removed.
- The MCP `show` and `studio` profiles gain `lumap_preview`: ask what a command would do (the verdict, the change line by line, the outline of each touched surface) without changing the show, its undo history or its unsaved flag.
- When Mote roams every ledge it leaps in an arc across the gaps between them instead of walking through the air.
- A song's right-click menu has *Rebuild cues on this track*: it makes only that song's cues again, to what was heard in it now, and leaves the other songs' cues and your own as they are (one undo step).
- *Delete this take* on a take's right-click menu asks first: the dialog names the film and its size, says it cannot be undone, keeps *Keep it* as the default, and deletes the take's beat cut only when you tick it. A take that is being recorded or cut cannot be deleted.
- The controller card's right-click menu sets the role of the controller you opened it on (Player 1 to 4, Room lamp, Show remote, Off), with its current role ticked.
- *Open last setlist* on the Show playlist card and in LIVE LOCK reopens the setlist you saved or opened last.
- Every source colour is live at `/source/<id>/color/r`, `g`, `b` and `a`. Right-clicking a colour button resets it to a new source's colour in one undo step, or copies its four OSC paths.
- A generator's inspector has *Move with the music*, with the parameter menu and a MIDI learn chip in Studio.
- The Content Library offers the Word, Split flap, Sun horizon and Bauhaus clocks as live widgets; Split flap and Bauhaus are wide, for a shelf. Library tiles show clocks at a fixed moment, a full to-do list and a sample photo in the photo frame.
- `cargo xtask check-docs` (in `cargo xtask ci` and CI's lint job) checks the documents' counts, the update and power defaults and the CLI command lists against the code, and validates every project snippet in the README, the guides and the site.
- New guides: Workspaces and Perform (`docs/workspaces.md`), Camera vision (`docs/vision.md`), and Widgets, clocks and looks (`docs/widgets.md`). The installer now installs every user guide and the Unity and Godot starter packs.
- Music played outside lumap moves audio-reactive looks through the Now Playing meter, room effects beat on a listened song's own beats and follow its bars, and the Audio scope draws sixteen frequency bands of what lumap's mixer plays.
- `/lab/state` reports `perf`: the median, 95th and 99th percentile of recent frame times.
- CI runs the phone remote's page tests, the Windows jobs run the video, sound and recording tests against the pinned ffmpeg the installer ships and the installer's update-in-place test, and there are property tests for lyrics, agendas, recording file names, settings and setlists, an accessibility check of every content inspector and dialog, and a scene-build time budget.
- *Centre sticks* on the controller card: let go of the controller for a second and lumap learns where each stick rests and takes that off from then on, before the deadzone, so a worn stick no longer nudges the paddle by itself. The card notices a drifting stick by itself ("Left stick drifts (rests at +0.15)") and puts the button beside the warning. The rest is kept per controller on this computer.
- Room Breaker difficulty (Chill, Normal, Arcade; `/game/difficulty`). Chill, the new default, starts the ball slower, caps its speed, speeds up only per wave, gives a wide paddle and five lives, draws a faint line where the ball will land, and eases the paddle along from the stick. Normal plays as before; Arcade is faster with a narrower paddle.
- The living-room atmospheres use the new pieces. Sunlit loft has a sun horizon clock and your day's agenda, and its day and night looks follow each day's sunrise and sunset. Vinyl listening room has a turning vinyl platter and kinetic lyrics in the Horology style. Breath and sanctuary has a word clock and a coherent breath pacer. Studio telemetry has a Bauhaus clock, the System HUD and status tiles in the Synthwave style. Fireside and seasons has a split-flap clock and a habit grid in the Cinema style.
- The room lamp's Paced breath and the breath rumble follow the Breath pacer on the wall (box, 4-7-8 or coherent), so the wall, lamp and controller breathe together. With no pacer on the wall, the lamp keeps its own 5.5 s breath.
- The room lamp flashes once when a Status tiles badge turns to something that needs attention (never during a blackout).
- The Day agenda honours cancelled repeats (EXDATE) and reads times in named time zones through the calendar file's own time-zone block, winter or summer time as on that date.
- The System HUD shows a temperature on Windows without administrator rights where the machine has an ACPI thermal zone, and reads processor, memory, graphics and disk on macOS.
- Audio-reactive looks move to music played in other apps while a Now Playing widget is on screen and lumap's own music is silent.

### Fixed

- A new version is published without waiting for the macOS build. The Mac is not released yet, and a shortage of GitHub macOS runners left 0.13.0 unpublished though every check had passed.
- An update stops everything running from lumap's folder before it replaces files: lumap,
  the ffmpeg and Python it brings, and a lumap that starts itself again while it closes. Until
  everything is gone it keeps looking, so the Windows Restart Manager, which once left CI's
  update test hanging, has nothing left to close. That test now gives each installer two
  minutes. One that runs longer fails the test and prints its log, lumap's log and every
  program started during the test.
- Opening a projector for *Place by light* no longer starts the automatic "has the projector moved?" check, whose white covered the patches the new camera was being aimed at; the check waits until the projector is free.
- An extra camera that fails, freezes or drops out no longer fails a scan; the scan says which camera it left out. Extra cameras' scans were paced as if they had no lag, and Walkaround made up depth.
- **Live Glare Check & Quick Scan Entry**:
  - Updated `glare::Run` with `white_field: false` to project black baseline then photograph the live projected show (`scan_pattern = None`) rather than overwriting with flat grey.
  - Fixed `quick_scan_room` to auto-place unplaced displays and `quick_room_effect` to open floating projector windows so room effects like `Snow that settles` appear immediately.
  - Drained `ScanStore::receive()` inside `Editor::tick_show` (and kept frames repainting while `scans.any_loading()`) so background-loaded scans from saved room spots and reopened shows finish loading immediately.
- **Room effects and Paint polish**: Snow, Marble run and Bouncing light now feel live shadows and settle on the scan's real ledges instead of poster print; Trace keeps the speed asked for and draws anti-aliased comets; Letters land on anything under their whole foot at any speed; Shadow fill and Shadow monsters no longer strobe against their own light and work on a dark wall (backlight, soft silhouettes, tracked monsters).
- **Paint**: each stroke keeps the brush, colour and width it was drawn with; a desk drawing camera is mirrored correctly; the light tracker no longer follows its own paint; a build or install without hand-tracking models says so; room and paint sources keep running when unrelated content changes.
- **Whole room**: a room effect or paint from the library now covers every scanned projector in one undo step, with a `Show on` list (whole room or one projector) in the inspector; the room's edges also use the lit photo and depth steps, so they show in a dark room.
- **Room Breaker**: no longer runs away on rooms with only low surfaces, is stepped and drawn once a frame, cannot tunnel through bricks on a long frame, and stays round on a two-projector stage; bricks follow their surface's perspective, the backdrop no longer shows beside warped surfaces, the picture is anti-aliased with a readable score, and a hand or light steers by its scanned place on the stage.
- **Mote**: stands on its ledge, patrols it by itself (`/source/<id>/patrol`), keeps its 24 fps cache and can snap its path to a scanned ledge; it is drawn smooth with glowing, blinking eyes.
- **3D illusions**: use their depth (globe, box hole, layered sprite), are round at 16:9, rest when still, fit viewpoints by least squares, and walkaround spots no longer reuse a stale or made-up scan map.
- The room lamp's one-message colour `/lightbar/rgb` is listed among the OSC addresses; the *Pin a point* tooltip says what a pin really is; a wide Perform window shows one `Master` fader, not two.
- **Room Breaker**: no longer runs away on rooms with only low surfaces, is stepped and drawn once a frame, cannot tunnel through bricks on a long frame, and stays round on a two-projector stage; bricks follow their surface's perspective, the backdrop no longer shows beside warped surfaces, the picture is anti-aliased with a readable score, and a hand or light steers by its scanned place on the stage.
- **Mote**: stands on its ledge, patrols it by itself (`/source/<id>/patrol`), keeps its 24 fps cache and can snap its path to a scanned ledge; it is drawn smooth with glowing, blinking eyes.
- **3D illusions**: use their depth (globe, box hole, layered sprite), are round at 16:9, rest when still, fit viewpoints by least squares, and walkaround spots no longer reuse a stale or made-up scan map.
- The room lamp's one-message colour `/lightbar/rgb` is listed among the OSC addresses; the *Pin a point* tooltip says what a pin really is; a wide Perform window shows one `Master` fader, not two.
- A made show's *Candlelight* scene puts the library look's own candle on the smaller surfaces and a low hearth glow on the biggest one, instead of a bed of flame everywhere.
- The Candlelight scene of a made show puts the look's own candle on the small surfaces and a slow hearth on the wall, in place of one fire everywhere.
- A MIDI controller that is pulled out and plugged in again is opened again by itself, once, and the status line says so.
- A source shown through a source quad that is simply the whole picture keeps the shape of its surface, so it draws exactly what no quad draws.
- Dropped audio files join the music at once, and the Music card marks the song that is sounding.
- Ambient pieces keep to a zone of their surface and can show in several parts of the day; an ambient piece's Settings lead back to Ambient.
- Room effects carry intensity, audio, clutter and camera settings with parameter addresses, and a controller reaches every projector of a whole-room effect.
- Editing a look's speed (or a room-edges light's, or a 3D illusion's spin) during a show carries it on smoothly instead of throwing it far ahead.
- Generators reuse their frame and layer buffers instead of allocating megabytes a frame.
- A Spout input moved to another sender no longer shows the old sender's last picture.
- Content library: the notification, device status and now-playing tiles show the widget at work instead of a blank; look previews keep their shape and fill in under Eco; thumbnails show each switch of a test pattern at once, and thin grids no longer alias.
- A shade chip that the ambient glow would cover switches the lamp to hold it, instead of being overwritten on the next frame.

- The right-click parameter menu now opens on a slider's rail, not only on its number box.

- A game surface that was deleted or sits on a switched-off projector now plays across the whole stage instead of on nothing.

- A copy of an automation gets its own id; before, it shared the original's.

- A click on the Ambient room canvas's chips (clocks, bars, looks, sounds) did nothing; a long piece name in Ambient ran under its brightness slider, which took the clicks and right-clicks meant for the name.

- The Ambient and Interactive panel's hidden scroll bar took clicks meant for controls at its right edge (layer Remove, the piece inspector's Done, the day strip's last cell).
- A rule tried with its *Test* button acts as a rule, not as a person: its first action (an
  atmosphere that dims the room, say) no longer starts the manual override that then refused
  the rule's own next actions.
- A Photo frame's folder and a To-do, Day agenda or lyrics file are read in the background: a slow disk or a sleeping network drive no longer freezes the wall.
- *Block surface* on a tilted or curved surface keeps the companion off the surface's own outline only, not its whole bounding box, so the bare wall around it stays usable.
- No scroll bar covers the right edge of a panel any more: every scroll area's bar sits beside its content, so controls laid at a panel's right edge take a click.
- The widget inspector's Minutes, Seconds per photo and brightness cap sliders have the right-click parameter menu, and so has the Clock glow slider.
- The manual, README, site and portfolio card describe lumap as it is: five workspaces instead of four steps, 61 generator patterns in nine groups, the five-tab phone remote, every CLI command, the real update and power defaults, today's scan button names, and which camera pictures can leave the computer.
- The Ambient panel no longer creeps wider frame by frame: the Atmospheres cards were four pixels wider than the panel, which kept growing and moved its controls out from under a click.
- The scan's *Switch camera* menu has an accessible name; workflow actions are pinned to exact commits; the coverage gate enforces the promised 85 % and prints each crate's coverage.
- The controller card lit a stick and printed its value without the deadzone, so a resting stick looked pushed; it now shows the value the game reads, with the raw value small beside it. *Controller connected* no longer draws underneath the source pill at narrow widths.
- Changing a parameter of a whole-room effect from the command palette, the Co-Pilot or the parameter menu changes every projector's copy, as one undo step.
- Room-edges sources keep running when other sources are reloaded, instead of being attached again.
- The photographic scenes (Astrolabe vault, Kyoto window, Abyssal hallway, Orbital airlock, Paper forest, Stop-motion village) no longer allocate a new light layer every frame.

## [0.12.0] - 2026-12-13

### Added
- **Honest Viewport Spaces & Unified Viewpoints (Phase 3)**:
  - Collapsed canvas modes into three mutually exclusive coordinate spaces (`Output Space`, `Room Camera Space: Main | <Aux> | Audience`, and `Stage Layout`) with an explicit always-visible `Room Optics Sim` badge.
  - Updated `Room Camera Space` to render per-camera photos and exact framing while supporting coalesced Quad and Bezier handle editing honoring surface locks and visibility.
  - Isolated `Overlays` and `Companion` dead-zone overlays per space and target output, unified `AudienceView` / `IllusionViewpoint` / `Walkaround` seats into `Project::viewpoints`, added `"Corners locked by Room View"` + `"Convert to Quad"` conversion in the surface inspector, and routed default `+ surface` actions to `current_projector()`.
- **Unified Asset Browser & Pick Surface Magic Wand (Phase 3)**:
  - Reorganized Design's Content Library into stable, non-reordering tabs (`All`, `Looks`, `Widgets` with all 16 regular & Ambient widgets, `Room FX` with `WHOLE ROOM` badge, `Creatures & 3D` with `Mote Pet` & 3D Illusions, clean `Project Media` with `Camera` live input, and `Patterns & Solids`), a consolidated `+ Add` menu, and a sticky `"Apply to:"` target bar.
  - Fixed `Tile::Room` / `Tile::Paint` canvas drag-and-drop to route through full-frame `WHOLE ROOM` projection, routed `roomview` edits through `StageArbiter`, and added Lightform-style `Pick Surface` Magic Wand `Tolerance` and `Edge trim` (`-10..+10 px`) controls.
- **3-Tab Surface Inspector, Live `configure()` & Shared-Source Controls (Phase 3)**:
  - Unified the Surface Inspector into three tabs (`Content` | `Transform` | `Masks & Pins`) with inline Video/Sequence transport (`Play`/`Pause`, `Restart`, `Loop`, `Position` scrub, `Speed`), extracted shared `source_settings`, removed `"Edit content settings..."` selection jumps and the duplicate Looks section, and added a `"Shared by N surfaces" -> "Make unique"` workflow.
  - Implemented live `configure()` updates for `TestPattern`, `Solid`, `SequenceSource` `fps` (plus `seek`/`playhead`), and `SpoutReceiver` senders without full `reload_sources()` stalls, and gated `SourceSet::sync` to skip redundant `configure()` work when source parameters did not change.
  - Added `Pet` (`scale`, `color`, waypoints), `Illusion` (`Anchor X/Y`, `Depth`, `Spin speed`, `color`), `Widget` (`Accent colour`, `Browse...`, 1-step `draft_field`/ComboBox undo), `Notifications` (`Scroll speed`, `Text colour`, `Passes`, `Band aspect`), `Camera device` selector, `Room::Letters` custom text, `Image`/`Video`/`Sequence` `Relink file...`, and `ParamAddress` + MIDI learn parity.

### Fixed
- Eliminated `main` macOS ephemeral port TOCTOU flake in `show_tests::opening_a_show_keeps_the_controllers_running` and `llvm-cov` `Pace` timing flake in `golive_tests`.

## [0.11.0] - 2026-12-13

### Added
- **Architecture & Headless Session Refactor (Phase 1)**:
  - Extracted the headless `lumap-session` crate decoupling `lumap-render` and editor state, removed blanket lint allows, and enforced workspace file-length (`<= 850` lines) and platform-isolation gates in `xtask`.
- **Studio Shell, Design System & Output Control (Phase 2)**:
  - Replaced the 4-step wizard with a 5-workspace studio shell (`Rig`, `Design`, `Perform`, `Live`, `Automate`) and Co-Pilot drawer, backed by `DesignTokens` and vector icon primitives.
  - Added the top-bar Output Status Pill and Monitor Picker popover, interactive Stage view positioning, linear white balance controls, unified `ActiveModal` shortcut/Esc precedence stack, universal scrollable modals, 3-path Welcome screen, and Command Palette polish.
- **Scene Outliner, Selection & Direct Manipulation (Phase 3)**:
  - Added the persistent Scene Outliner with `SurfaceGroup` support, full-row drag-to-reorder, pinned visibility/lock icons, gapless Z-order maintenance, and `Ctrl+[/]` (`Shift` for back/front) ordering hotkeys.
  - Added `SelectionSet` multi-select (`Ctrl/Cmd+click`, `Shift+click` range, `Ctrl+A`, marquee box drag), hidden-layer click-through, `Alt+click` occluded layer cycling, live surface-to-surface snapping with guide lines, Bezier anchor-with-tangent dragging and patch resampling, direct mask edge vertex insertion/deletion, `Space+drag` / pinch / trackpad canvas navigation and `Shift+2` zoom-to-selection, 4-corner/4-edge crop handles, and multi-select batch inspector actions.

## [0.10.0] - 2026-12-12

### Added
- **Lab Automation, Rig Diagnostics & Editor Parity (Batches 8, 10, 11)**:
  - Added `GET /lab/rig`, automatic lab scan sheet close on completion while preserving `scan_outcome`/`warnings`, `POST /lab/ambient/lint` & `POST /lab/lint` wall/frame checks, and dark-hour `POST /lab/preview/schedule` queueing (`ScheduledPreviewQueue` exposed via `/lab/state.scheduled_previews`).
  - Added editor-only lab actions (`delete`, `duplicate`, `lock`, `align`, `curve`, `mask`, `scan_control`, `illusion_viewpoint`), `SHORTCUTS` help completeness verification, and the `By::Zone` / `CONTROLS` intent registry with complete lab parity.
- **Procedural Pet, 3D Illusion Viewpoints & Spatial Text/Scan Polish (Batches 8–11)**:
  - Added the built-in procedural Mote `PetSource` (`PetPose`, `PetMood`, `/source/<id>/{position,scale,pose,mood}`), named `IllusionViewpoint` homographies, and `IllusionSource` (`Globe`, `BoxHole`, `Sprite3d`) with inspector controls.
  - Added sharper depth-step edge detection, `best-place-for-text` surface legibility ranking, `text-places` readable band suggestions, and camera-turn zone reorientation.
- **Ambient Mode, Phone Remote, Show Countdown & Game Mode (Batches 8–10)**:
  - Added presence-driven Ambient Mode activation, spatialized near-people ambient audio cues, live ambient layer editing, ambient travel continuity validation, Phone Remote Room Lamp & Light Bridge controls, live show countdown telemetry, Room Breaker procedural audio SFX, and baked warp transforms in Game Mode Stage Kit export.
- **Assistant Loop, Multi-Camera Calibration, Editing & Vision (Batches 12–16)**:
  - Added an autonomous agent loop and motion-preview route (`POST /lab/preview_clip`) with multi-frame strip stitching.
  - Added full multi-camera setup and room calibration: auxiliary camera models & status cards, synchronized multi-camera room scan, Sightline action-cam UDP/Wi-Fi streaming & SD-card clip fetch with flash alignment, multi-view scan merge & camera-move separation, second-camera *"Place by light"* feedback, *"Looks right from here"* audience view, *"Seen from"* aux-camera mapping, parallel multi-angle show take recording, and bar/beat-synced `-c copy` multi-camera montage cuts.
  - Added multi-camera room interaction: side-camera people-in-beam eye-safety dimming (`shadow.rs`), two-camera stereo depth triangulation with virtual lighting & water-level masks (`depth.rs`), and two-view 3D fingertip touch-vs-hover cue triggering (`touch.rs`).

## [0.9.0] - 2026-12-11

### Added
- **Docs Hub, Portfolio, UX & Scan Polish**:
  - Added the searchable GitHub Pages Documentation Hub (`site/docs.html`), updated `README.md` and `.portfolio/project.json`, polished scan/projector-preview/overlay UX flows, automatically turned controller lightbars off prior to scans, and synchronised post-scan reveal sweeps with detected controller locations.
- **Lab Automation, Calibration & Show Playback (Batches 1–3)**:
  - Added in-process `LabCore` with `History::undo_to`, `/lab/vision/{to_projector,snap}`, and serialized `POST /lab/preview` queuing (`{projector, png, seconds}`), plus the top-bar Lab activity pill (`X-Lumap-Lab-Client`), activity popover (`GET /lab/activity`), *Pause the lab* / *Resume* (HTTP `423`), `'Lab: ...'` toasts, Lab progress card, Presenter overlay, and person-comes-first busy guard.
  - Added per-output RGB `gain` calibration sliders, `"Measure from white photo"` white-balance calibration, and GPU/software post-pass parity.
  - Added `backdrop` ambient masking so text-bearing pieces stay legible regardless of draw order, ambient room-light adaptation (`adapt_to_room_light`), graceful camera wake waiting on scans/checks/recordings, automatic projector footprint check on open / Go live, and a multi-show *Show playlist* runner with per-entry record opt-in.
- **Ambient Mode & Scan Diagnostics (Batch 4)**:
  - Added projector-followed ambient geometry (`follow_projector`), ambient style packs (`StylePack` + `/api/ambient/style_pack`), click-free ambient sound mixer crossfades, `/lab/ambient/lint`, and `/lab/glare-check`.
- **AI Assistant, Companion MCP/Rigging/Voice & Lens Calibration (Batches 5–6)**:
  - Added the in-app AI Assistant side panel (`claude` subprocess), Phone Remote *Ask* tab (`POST /remote/ask`, `/remote/assistant`, mobile Approve/Skip), and local pre-flight check, named surface snap, prompt-to-show designer, and `<show>.assistant/notes.md` persistence.
  - Added multi-camera lens distortion solving from room scans (`lumap-vision`), AI Companion MCP server (`POST /api/companion/mcp`, `lumap mcp-companion`), layered and sprite-sheet avatar rigging, and wake-word / push-to-talk microphone STT filtering (`CompanionEventKind::UserSpeech`).
- **Testing & CI Gates (Batches 5–6)**:
  - Added property-based fuzzing (`proptest`) across parsers, OSC, HTTP, and vision modules; live HTTP Remote, `LabServer`, UDP OSC, CLI, autosave crash-recovery, GPU-loss resume, and multi-output E2E tests; default-features and `build-macos` CI gates, `LUMAP_REQUIRE_FFMPEG=1` in coverage, per-crate coverage floors and `#[test]` verification in `xtask`, `--features spout,hands` in `installer/build.ps1`, and Python unit tests for `scripts/lab/lab.py` and generated Companion SDK clients.

## [0.8.0] - 2026-12-11

### Added
- **Responsive desktop layout, widget scaling & phone remote completeness**:
  - Clamped side panels, floating action bars, modals (*Settings*, *Go live*, *Command palette*, *Keyboard shortcuts*, *Scan*, *Alignment*), canvas legends/tooltips, and toast stack across `800×500`–`4K` windows, plus Bezier drop-target perimeter outlines and `tex.set` live camera preview reuse.
  - Hardened extreme widget aspect ratios (`0.2×`–`20×` and non-finite guards) across `NowPlaying`, `DeviceStatus`, and `shape_of` (including `BezierMesh` surfaces), and added an explicit `#ambient-sound-level-pct` percentage readout and responsive breakpoints (`≤ 380 px` / `≥ 720 px`) to the phone remote (`remote.html`).
- **Power & Energy Saver mode & automatic controller lightbar dimming**:
  - Added *Power & Energy Saver* settings (`Auto`, `Always on`, `Off`, configurable laptop and controller battery thresholds, controller lightbar dimming toggle, and idle editor preview throttling) in *Settings*.
  - Automatically dims connected DualShock / DualSense lightbars (to 35 %, or 15 % under 10 % battery) when OS Energy Saver is active or laptop/controller batteries drop below threshold; never dims projector walls or live Show Mode playback.
- **Unified REX UI/UX polish, Command Palette, Show Mode Operator Deck & Phone Remote parity**:
  - **Command Palette (`Ctrl+K`) & global chrome**: added fuzzy `Ctrl+K` modal jumping directly to any step, Step 4 sub-tab, surface, cue, canvas overlay, saved spot, or action; stabilised top step tab widths so checkmarks never shift labels; added collapsible top coach bar (`×` / *Menu ▸ Show coach bar*), unified bottom-right toast stack, clickable status-bar pills (*OSC*, zoom `%`, *snap*, *unsaved*), scrollable *Settings* (with *Browse…* buttons) & *Go live* checklist (with heaviest-source FPS attribution), clickable projector cards in Setup, and expanded Welcome *Start from a saved spot* / *Recent shows* with per-row removal.
  - **Focused Canvas, Content Library & Scan Diagnostics**: split Step 2–3 toolbar actions into *View* (`Edit on the wall`, `Stage view`, `Fit view`) and compact diagnostic strips (*Scan views* & *Overlays* with *Focus map* + *Preview focus* + hover blur tooltip + *Unreached shadow areas* + *Room features*); redesigned Step 3 Content library into visual thumbnail cards grouped by *All*, *Scenes*, *Illusions*, *Generators*, *Widgets*, and *Media* with room-readiness badges; unified mapped *Room spots & backups* across Menu and Map; added interactive canvas dead-zone & Companion anchor handles plus an off-thread *What your AI sees* live preview.
  - **Step 4 Organisation, Ergonomics & Booth Controls**: reorganised Step 4 into *Show*, *Room*, *Interactive*, and *Control* sub-tabs with a persistent *← Back to Show* breadcrumb on surface edits, unified *Room Lamp* configuration, project-populated Automation trigger/action pickers, two-line 310 px Ambient piece cards with percent sliders, drag-to-reorder Music tracks with live Jukebox progress, disabled-reason hints & summary on *Show maker*, *Open recordings folder*, click-to-edit cue lamp swatches, and a scrollable Show Mode booth deck (*GO*, *Stop fade*, *Blackout*, *Master*, *Record*, *Ambient*, collapsible QR remote, Escape countdown banner, and two-tap touch *Unlock editor*).
  - **REX Phone Remote (`crates/lumap-control/assets/remote.html`)**: restyled into the REX dark palette with a sticky *GO* / *Stop fade* (`POST /api/cue/stop`) / *Blackout* bar, four mobile tabs (*Show*, *Room*, *Companion*, *Game*), keyed in-place cue reconciliation (no DOM reset mid-tap), pruned/toggleable Output and Surface controls, Room *Ambient* / *Room Lamp* / quick *Automations* notice controls, *Companion* mood/say/card/tap-to-move pad & opt-in live vision preview, and continuous `pointerdown`/`pointerup` Gamepad steering.
- **Granular AI Companion vision simulation & masking (`lumap.companion.v1`)**:
  - Added *What your AI sees* controls in Step 4 (*AI Companion*), `[companion.vision]`, `GET /api/companion/view.png`, `GET /api/companion/zones`, `GET /api/companion/events?since=`, `POST /api/companion/{vision,surfaces}`, `GET /lab/companion/view.png`, `GET /lab/companion/zones.json`, `GET /lab/companion/events.json?since=`, and updated Python/Node SDK clients (`view_png`, `zones`, `events`, `set_vision`, `set_surface_policy`).
  - Added automatic show-pause (`pause_during_show`), configurable inactivity sleep (`idle_sleep_seconds`), scanned high-clutter keep-dark avoidance (`auto_avoid_clutter`), adaptive speech-bubble legibility scaling (`adaptive_text_scale`), and scanned `room_features` in `zones`.
  - Users and developers can toggle Simulated Wall (focus blur + cast shadows + room washout), Clean Projector, Split Compare, or Live Camera (privacy-gated); independently mask out blurry zones, shadowed zones, user dead zones, or unmapped areas as pure black, transparent PNG cutout, or dimmed hatch; allow or block individual mapped surfaces; overlay surfaces/dead zones/safe spots; and inspect a live *Preview what your AI sees* thumbnail right in the editor.
- **Batch 1 room-mapping & automation upgrades**:
  - **Room features (`room_features`)**: extracts ledges, thin horizontal lips, corners, and keep-dark clutter zones from ready projector scans (`/lab/scan/<id>/features.json`), surfaced in Step 3 (*Room features* with *Put light here* shortcuts).
  - **Unreached shadow areas (`unreached`)**: computes per-scan unreached camera pixels and occluding edges (`/lab/scan/<id>/unreached.png`), attaches `occlusion` notes to surfaces in `/lab/state`, and warns beside occluded surfaces in Step 2 (*Map*).
  - **Snap outlines to edges & Level text surfaces**: *Snap to edges* (`{"do": "snap_edges"}`) pulls each quad side onto the strongest edge in the scan's white photo, and *Make level* (`{"do": "make_level"}`) squares tilted surfaces to real horizontal and vertical on the scanned wall.
  - **Automations (`When -> IF -> Then`)**: expanded IFTTT rules with sun events, weekday/time schedules, battery-low, Wi-Fi lost, room-empty, music, and projector-moved triggers; `TimeBetween` / `AmbientIs` / `ShowRunning` conditions; `run_during_show` protection (rules pause during shows unless enabled); `Blackout`, `ShowSurface`, and `FlashSurface` actions; five built-in templates (`sunset_evening`, `messages_hallway`, `battery_low_status`, `nobody_home_blackout`, `friday_night_mix`), last-fired timestamps, and *Try it* buttons.
- **Saved room spots, Export & Import (`lumap-map.toml`)**: move a projector between locations and recall calibrated setups (projector placement, blends, colour balance, surface warps/masks/pins, plus companion camera scans) in one click from Step 2 (*Mappings* toolbar menu & *Room spots & backups*), *Menu ▸ Room mappings*, the welcome screen's *Start from a saved spot* card, drag-and-drop onto any window, `/lab/act` (`save_mapping`, `apply_mapping`, `export_mapping`, `import_mapping`, `delete_mapping`), or CLI (`lumap export-mapping`, `lumap import-mapping`, `lumap mappings`). Applying a spot onto a show preserves existing surface content assignments by id.
- Forty-five built-in looks and out-of-the-box live widgets:
  - **Curated Scenes (`Scenes`)**: twenty-one photorealistic architectural, deep-sea, cosmic, story-driven, and sculptural projection looks bundled directly into lumap with zero external media needed — *Astrolabe vault*, *Kyoto rain window*, *Cathedral corridor*, *Kintsugi moon*, *Cove molding*, *Water caustics*, *Cartographer compass*, *Abyssal hallway*, *Orbital airlock*, *Escher stairwell*, *Bioluminescent jelly*, *Monolith rift*, *Floating Saturn*, *Nocturnal alley*, *Tesseract prism*, *Clockmaker workshop*, *Neon subway portal*, *Paper-cut forest*, *Ukiyo-e torii storm*, *Cathedral stained glass*, and *Lantern attic village*.
  - **View-independent Optical Illusions (`Illusions`)**: seven comfortable, contrast-capped motion illusions (*Cafe wall*, *Barber pole*, *Infinite shaft*, *Spinning column*, *Stepping feet*, *Lilac chaser*, and *Waterfall drift*) that hold their effect from anywhere in the room.
  - **Now Playing widget (`now_playing`)**: native live panel reading the computer's active media session (title, artist, source app, album art thumbnail, timeline progress, and playing/paused state via WinRT SMTC) and master speaker volume/mute state via CoreAudio, rendered alongside an animated harmonic spectrum visualizer across four styles (*Atelier*, *Minimal*, *Neon*, *Retro*) with live `/source/<id>/*` parameters (`style`, `show_art`, `show_visualizer`, `show_volume`, `show_progress`, `color`, `peak`, `wide`).
  - **Content Library Widgets & Ambient Settings shortcut**: a dedicated *Widgets* filter tab in Step 3 lets users click or drag live widgets (*Now playing*, *Device status*, clocks, notifications) onto any surface with automatic aspect measurement, and Step 4's Ambient card adds a *Settings* shortcut on every piece to customize it live in place.
- A designed notifications banner. *Banner style* (`style`: `rich`, the default, or `plain`) draws the app's name in small capitals in a rounded outline of the app's own colour (60 % of the letters' height), the title in Inter SemiBold with an underline that draws itself, a small dot, and the body in Inter Regular, on a feathered plate of the accent at about a tenth of full light. Each app's colour comes from a stable hash of its name onto 12 OKLCh hues at one lightness and chroma (*A colour for each app*, `app_colours`); a framed picture's colours win when the words follow the frame. *Banner entrance* (`entrance`: `sweep`, `rise`, `none`) brings a new notification in on its first pass in under 0.9 s: a soft light bar that leaves the words behind it, or letters rising 6 px one after another. A slow glint crosses the letters once a pass, a spark leads the line and a pulsing new-badge dot fades after the first pass, none brighter than the words. `plate` turns the plate off. Each is a parameter address and an inspector control; no schema bump. The em dash between title and body is gone, and dashes in a notification's own text are cleaned out (a pause becomes the dot, a range a hyphen). `plain` keeps the first look with a dot for the dash.
- The notifications glow flashes the whole surface twice to its cap (0.42 s apart, under three flashes a second) the moment a notification arrives, before its slower swell and heartbeat, so a hallway lights up unmistakably. Its `style` follows the banner's, so its timing still matches the banner's crossing exactly.
- The scan checks itself. After a full scan lumap scores the projector's picture for doubt in 64 px tiles (unread or guessed, coarse-only, neighbours disagreeing, glare, washed out, too dark, depth edges, weighted along surface outlines), joins them into boxes and reads the worst again close up, one by one, each with settings of its own (glare dimmed to 110 or lower on black, dark and washed places at full level photographed slowly, finer stripes at edges), at most 6 places and about 4 minutes. Each box is lit and dark first and left, "too bright here to read", where the projector adds under 3 grey levels. A close-up is merged only where it agrees with the map around it (finer beats coarse, holes filled, disagreement flagged and left), the map is rebuilt and `scan.toml` records each place (`[[closeups]]`). The sheet names the places and the time left and can *Skip the close-up checks*; *Check unsure places close up after a scan* in Settings turns it off; *Scan closer* on a surface's inspector and the lab's `{"do": "scan_closer"}` check one surface or box by hand; `{"closeups": false}` on `/lab/scan` leaves them out.
- Device status: a new piece of content, `device_status`, a live panel of the laptop's battery, its Wi-Fi and the phone's battery (through Phone Link), drawn by lumap itself in one of four styles: *Orb* (a glass orb of liquid, a beacon whose rings follow the signal, a phone filling up), *Minimal* (line icons in a thick ring gauge), *Neon* (glowing tubes that flicker when something changes) and *Retro* (pixel-art segments and LCD digits). Each state moves in its own way: charging flows and pulses upward, full glows calmly, low breathes amber, critical pulses red once a second (never a flash), weak Wi-Fi stutters, offline and an unlinked phone fade in and out crossed through; plugging in sends a spark into the icon and every change has a short animation of its own. The items show or hide one by one, labels are optional, the Wi-Fi network's name is off the wall unless *Show the network name* is ticked, and `color` and `peak` set its colour and brightness cap; the panel lays itself out in a row or a stack by the shape of the place it is put on. Every setting is a live address (`/source/<id>/style`, `show_laptop`, `show_wifi`, `show_phone`, `show_labels`, `show_ssid`, `color`, `peak`, `layout`, `wide`). The readings are taken on a thread every 20 seconds on Windows (WMI, `netsh`, and only the battery line of Phone Link's Start menu card); elsewhere every item says unknown. The lab's `{"kind": "device_status", "style": "neon"}` content puts one on the wall with `ambient_put`.
- Framed notification pictures. A notification's picture now fills most of the banner's height (*Picture size*, `picture_scale` 0.92, `/source/<id>/picture_scale`), whole and in its own shape (wide ones fitted, not cropped), drawn at the size shown rather than blown up from a 128 px thumbnail, and in its own colours: no longer tinted by the letters, the brightness cap scales its OKLab colour evenly so hue and saturation survive, with a gentle contrast lift for a grey wall. *Frame notification pictures* (`frame`, on) sets it in a dark mat (8 % of its short side, the bottom a quarter heavier) and a thin frame (4 %) with concentric rounded corners and a soft glow. The frame's colour comes from the picture: a seeded k-means (k = 5, OKLab, vivid samples weighted up) finds its palette, the most chromatic swatch with a real share is its accent, and *Frame colour* (`frame_harmony`: `auto`, `analogous` +-30 degrees, `complementary` 180, `split` +-150; auto picks complementary for grey or one-hue pictures, analogous for busy saturated ones, split between) turns its OKLCh hue; the lightness is the one nearest 0.68 that is at least 0.12 OKLab Delta E from the picture's edge and 4.5:1 against a dark wall, with chroma lowered at fixed lightness and hue until it is in sRGB gamut. *Words follow the frame colour* (`text_follows_frame`, on) draws the app name in the frame colour and the words in a lighter tint of it. Each is a parameter address and an inspector control; no schema bump. The glow's timing counts the frame.
- Camera rotation: a phone mounted on its side shows the room upright. *Rotate left* and *Rotate right* under the camera in Setup turn its picture a quarter at a time, *Mirror* flips it, and each turn finds the black bars a portrait phone sends either side of the room and cuts them off. Once a projector is scanned, *Rotate to match the projector* offers the turn that puts the projector's top at the top. Kept in the show as `[camera.view]` (`turn`, `mirror`, `crop`; no schema change) and applied where camera pictures enter lumap, so every view, scan, check, lab photo and recording sees the room upright. A scan keeps the view it was taken in (`scan.toml`'s `view`) and is not used while the camera is turned another way: the card says to scan again, and turning back brings it back. The lab's `{"do": "camera_rotation", "degrees": 90}` sets it.
- Careful scan, for daylight. A scan turns careful by itself when its white and black photos show a bright room where much of what the projector lights is washed out (pale paint near the top of the camera's range, the projector adding a few levels): each stripe is photographed slowly (a 1.8 s settle after the camera shows it, the median of seven frames), stripes three levels apart are read, the finest three pairs are left out, and places that read only the coarse stripes are kept as lower-rank readings. Laid over the projector's earlier scan from the same place, it fills where that one read nothing. *Scan carefully (slower, for daylight)* under *Scan the room*, *Try again carefully* on a failed scan, and `{"careful": true}` on `/lab/scan` ask for it; the sheet shows *careful, for daylight* and the time left at the careful pace, and `scan.toml` says `careful` and `merged`.
- Focus map and Preview focus, on the canvas toolbar once a projector is scanned. *Focus map* lays the scan's measured focus over the canvas (clear where sharp, signal where soft, live where blurred, grey where unread) with a key in projector pixels of blur, and the blur under the pointer. *Preview focus* draws the canvas and stage previews blurred place by place by that blur (a GPU mip-pyramid pass, never on the projectors), so text and fine lines can be tried where they will go. The lab's state reports both as `focus_view`.
- Alignment check: does every side sit on its real edge? *Check alignment of all surfaces* (Setup and Map, nothing selected) or *Check this surface's alignment* (a surface's inspector) projects the outlines as thin lines on grey, photographs them with and without, and measures every side against the object's edge sample by sample in camera pixels: a straight side as offsets at its two ends (a slanted landing is straightened), a curved outline point by point. The sheet shows the photo with each side in signal (within 1 px), the live colour (off) or grey (not measured) and its offset, and says why a side was not measured (on the projector's frame, outside the scan, too short, no edge, no line, over-exposed): never counted as aligned. *Apply corrections* moves corners, mask points or a mesh's edge as one undo step, *Check again* measures afresh, *Apply and check until aligned* repeats up to three rounds. The lab's `{"do": "align_check"}` answers per-side offsets as JSON. The maths is `lumap_vision::align`, the show skill's `side_samples` / `end_offsets` / `nudge_curve` loop with tests.
- Two modern clock faces. Orbit is a dial of hour dots and two hands, with the minute counting down round the rim as a ring of dots that a bright one eats, one a second. Pulse is hours and minutes with a colon that ticks and tocks (and swells every ten seconds), and the minute running down in a row of dots underneath. Neither shows seconds as numbers. Both are in the ambient step's menu and the lab's `"face":"orbit"` / `"pulse"`.
- Notification pictures: a notification that carries a picture (a photo or GIF a phone message sends through Phone Link, read from the toast's hero or inline image) shows it on the banner as a rounded thumbnail at the head of its words, travelling with them on every pass, a GIF playing as it goes. Tinted by the letters' colour, held under `image_peak` (0.6, `/source/<id>/image_peak`) and faded with the words; decoded off the frame thread, no larger than 512 px and 8 MB. *Show notification pictures* (`images`, `/source/<id>/images`) turns them off for privacy. The glow keeps time with the picture's width. The lab's `notice` takes `"image": "<path>"`.
- Notifications glow: the banner's companion for far, out-of-focus places (doors down a hallway). No words: each notification swells from the surface's centre in two or three easing rings, breathes with a heartbeat for as long as the banner scrolls it, then fades over 1.5 s; another one mid-glow swells again without a jump. Warm amber by default, capped at `peak` 0.6 (`/source/<id>/peak`). *Notifications glow* in the ambient menu, `{"kind":"notice_glow"}` in the lab.
- Notifications banner: an ambient piece that shows the computer's own notifications as they arrive, scrolling across in large letters on a dark band (Windows; nothing is logged). The lab's `notice` action shows a test one.
- Lab photos: a phone camera that drops to a sign part way through a photo is waited for (and restarted once) instead of answering 503 at once.
- Ambient changes made while live (a piece, a sound, the mute) are written into the show file two seconds after the last one, like a projector's settings, so a restart brings the scene back as it was.
- Ambient sound: a piece of the ambient scene can make a sound, heard from where it is on the wall (left or right) and as near or far as it is (farther is quieter and duller). A sound can follow a track so it moves with a character and goes muffled while it is hidden. *Ambient sound* in the top bar and the show-mode screen, the M key, `/ambient/sound` and the lab mute it; *Ambient sound level* and `/ambient/sound_level` set how loud.

### Performance
- **GPU preview target bucketing, Eco gating & off-thread whole-room compose**:
  - Bucketed non-output preview/stage GPU targets to 64 px steps, clamped `GpuRenderer::render_to_image` and composite targets to `max_texture_dimension_2d`, and pruned stale GPU composite/focus targets when outputs change.
  - Cached `RoomOptics::max_blur` instead of scanning `BlurField` per frame, moved `room_canvas` software composition onto a background worker thread with `tex.set` reuse and Eco cadence throttling, gated Companion remote PNG/preview renders on Eco mode, cached failed Companion avatar paths against repeated disk lookups, and hashed Companion surface/dead-zone/policy state for immediate `SafeMap` invalidation.
- **End-to-end runtime optimization suite**:
  - Eliminated unnecessary idle UI repaints, throttled Content-step library polling, offloaded phone remote JPEG/RGBA encoding and companion vision previews off the UI thread, cached focus zoom previews & scene geometry, and reused GPU source textures, mask buffers, and focus-pyramid intermediate textures.
  - Added a persistent worker pool with stripe buffer recycling for CPU frame generators (`Frame::from_fn_shared`), incremental `SourceSet::reload_diff` reloads that keep unchanged cameras/videos/widgets running, `rests()` gating on widgets and `speed == 0` sources, `O(w * h)` sliding-window `Canvas` blur and tight arc/outline bounds, pre-sampled 256×256 curated JPEG caches, and allocation-free buffer reuse across cue fades, `SafeMap` 2D summed-area tables, `EdgeBlend` LUTs, and `lumap-vision` / scan pipelines.

- **Soft surfaces are known.** Each surface now gets its own share of the scan's troubles and
  its focus. A surface out of the projector's focus, or one the scan read badly over, is
  flagged in its inspector and in the Content step's library ("box is out of focus: no text
  or thin lines"). The show maker keeps chases, outlines and other thin looks off it.

- **Whole room on the canvas.** Step 2's *Whole room* toggle shows the room as the camera sees
  it, lit by every scanned projector's output at once, with each surface outlined where the
  camera sees it (the selected one in signal). A click on the picture selects the surface
  there, whichever projector throws it.

- **A room comes back by itself after a restart.** *Settings ▸ Start with Windows* (and an
  installer option) starts lumap when Windows starts, straight into
  `lumap show <file> --start-up`: live, the ambient scene up at once, every projector window
  on the display it was placed on (waiting for a projector that wakes late, and finding a
  display Windows numbered afresh), and the show's camera when it answers. Nothing waits for
  the camera. `lumap show` with no file goes live with the show opened last.

- **Projector settings changed live are saved.** A soft edge, the blend gamma or a projector's
  colour changed in show mode from the phone, OSC, MIDI or the lab is written to the show file
  by itself two seconds after the last change, and when show mode ends or lumap closes. Nothing
  else of the live show is.

- **Design on the room.** A `room_view` source lays content over the camera's picture of the
  whole room; every projector with a scan shows its share, warped through its scan's
  camera-to-projector map, so one piece of content spans every surface and projector. Cells of
  the warp that straddle a depth step of more than about 14 camera pixels are left out, so
  content does not smear across the edge of something in front of the wall. Library ▸ *Design
  on the room* lays content over every scanned projector in one step; `lumap render` draws room
  views from the scans beside the show. A golden case (`room-view`) draws through a made-up
  scan of a wall with a box in front of it.

- **Edges of the room.** A `room_edges` source finds the room's edges in a scan's photo with
  the projector dark (`black.png`) and runs a soft light along them, in camera space, as content
  for a room view. Its light's speed is live at `/source/<id>/speed`.

- **Recordings show the show, not the room.** A recording is cut to where the projectors
  show (the mapped surfaces as the camera sees them, else all their light), with a margin, at the camera picture's own shape, so the film is the projection and
  plays like any other video. `lumap crop-recording VIDEO SHOW` does the same to a recording
  made before.

- **A shared to-do list for everyone working on lumap.** `todo/` holds one file per task and
  `scripts/todo.py` lists, claims and finishes them; a claim is atomic and seen from every
  worktree at once, so several agents can work from the list without taking the same task.
  CI checks the list.

- **A projector that moved since its scan is said to have.** `POST /lab/projector_check`
  puts a projector white then black for a photo each and compares where its light lands with
  where it landed at the scan, the camera's own move taken out, so a knocked, re-zoomed or
  keystoned projector is caught in seconds, before a show, without scanning again. By day,
  when the camera sees its light only on the dark surfaces, that is not taken for a move: it
  says so, or that it cannot tell in this light.

- **A surface's crop can be set live.** `/surface/<id>/crop/x`, `y`, `w` and `h` (0 to 1 of
  the source) are parameters like any other, for OSC, MIDI, cues, undo and the lab; the
  crop is kept inside its source.

- **The camera can be held off.** `{"do": "camera", "busy": true}` in the lab closes the
  camera and makes everything that would use it say at once that it is busy (the phone is
  taking a call) until it is released. The lab's state also says in plain words when the
  camera has moved since the scans and what that puts off.

- **Where the projector is out of focus is known.** A scan now measures how much contrast
  each stripe width keeps at every camera pixel (`sharp.png` beside the scan), and the lab's
  state gives each surface `seen`: the finest detail that reads on it, how dark it stays with
  the projector black, and plain words for a soft one ("nothing thinner than about 32 px will
  read on it"), so text and clocks can be kept off a box too near the projector, and put
  where it is sharp and dark.

- **The camera stays framed.** The camera is kept open for a minute after each lab photo,
  for 30 minutes with `{"do": "camera", "hold": true}`, and while the Map step is in use on
  a scanned rig: a phone's camera opened afresh can frame the room up to a hundred pixels
  differently, which a scan does not survive. Each lab photo's `X-Lumap-Framing` header says
  how far its framing is from each scan's.

- **Camera names stay on the machine.** Lab answers call cameras `camera 1`, `camera 2`, and
  actions accept the alias, so a phone named after its owner is never passed on.

- **The rig survives a new show.** `{"do": "new", "keep": "outputs"}` keeps the projectors,
  their scans, their windows and the camera; `open` keeps the camera and the projector
  windows. A lab recording can be given a `name`.

- **Too shallow to map.** A found surface whose face the projector's light only grazes (its
  pixels stretch over 2.5 times more than on the main wall) is hatched and labelled "too
  shallow to map" on the wall photo; `GET /lab/found/<id>` gives each surface's `stretch` and
  `shallow`.

- **Named pins.** "Pin a point" in the Map step puts a named point on the selected surface
  where the wall photo is clicked ("nose", "keyhole"); it moves with the surface. The lab has
  `pin`, `unpin` and `GET /lab/surface/<id>/pins`, which answers each pin in the surface's,
  the output's, the projector's and the camera's coordinates.

- **Many outlines checked at once.** `POST /lab/outline_check` takes `outlines`: those that
  share an edge (whose lines would read as one) are split into sets photographed apart, after
  one grey photo for all, and each outline gets its own answer.

- **Ambient: what the room shows between shows.** Step 4 has an Ambient card: put a clock or
  a look on any mapped surface, tick *Show between shows*, and while live the scene fades in
  whenever the room has been quiet, steps aside on GO and comes back when the show is over.
  Pieces borrow their surface's shape, so re-mapping moves them; adding one never touches the
  others; all of it can be changed while live. A new Clock content (hands or digits, local
  time). `A`, the phone remote, `/ambient/on`, `/ambient/hold` and `/ambient/toggle` show it
  or send it away. The lab has `ambient`, `ambient_put`, `ambient_remove`, `ambient_clear`,
  `ambient_keep_wall`, and `add_source` and `set_content`, which put content into a show
  without reopening it; `param` now works while live. A piece can have hours of its own:
  one of eight parts of the day from *Dawn* to *Night*, or any `from` and `until`, and the
  scene swaps its pieces by the clock. A clock can glow (`glow`) and its digits can be drawn
  `wide`, three times as wide as tall, for a shelf or the space under a counter.
  A room that idles in Ambient is always live, and it can still be checked: while no show
  runs, projector and outline checks, close-ups, patterns and identify borrow the wall and
  give it back; while one runs they wait.

- **One picture across surfaces.** Right-click a surface for "Share one picture" (with the
  others selected) or "Across the room": one source is laid across them as the camera sees
  the room, each surface showing the part where it stands, in perspective, with nothing in
  the gaps. A surface now reads its source through a quad (`source_quad`), drawn the same by
  the oracle and the GPU. The lab has `across_room`, `share_picture` and `own_picture`.

- **Any moment of a film on the wall.** A film's inspector has a Position bar: drag it, paused
  or playing, and that frame is on the wall within a frame or two. The lab's `seek` does the
  same, so a frame can be photographed on the real objects without playing up to it.

- **Square to the object.** Right-click a four-corner surface on a scanned projector: its
  corners move so its picture is a rectangle on the face it lies on, as the camera sees it
  (the face's plane comes from the scan), optionally with a checkerboard to judge it by. The
  lab has `square_surface`.

- **The camera has moved.** While the camera is on, lumap compares its picture with each
  scan's photo of the room every 15 s (by edges, so a different light does not fool it). A
  nudged phone used to put every outline a few pixels off with nothing to say why; now the
  status bar says "Camera moved N px since the scan" with Re-align (shift the scans to the
  camera, nothing projected) and Rescan. The lab has `GET /lab/camera/drift` and
  `follow_camera`.

- **Light stays off depth edges.** A surface made from a found area or a picked object pulls
  the sides that run along a step back in the room (the front edge of a thing standing before
  the wall) in by 4 projector pixels, so light meant for it does not spill onto what is
  behind. "Keep light off depth edges" is ticked by default; the lab's `outline_surface`
  takes `guard` and answers with the sides it pulled in.

- **Balance levels.** Each surface has a level (`/surface/<id>/level`, a slider beside
  Opacity, a small bar on its layer when below full) that scales how bright its content is
  drawn. "Balance levels" in the Map step, or `{"do": "balance_levels"}` in the lab, sets them
  from the scan: a white box beside dark furniture sends back several times the light and
  glares flat white, so it is brought down towards the darker surfaces. One undo step.

- **A close-up scan of one object.** `POST /lab/closeup` scans a box of the projector's
  picture again and reads it into the room scan. The rest of the picture is held at a steady
  grey so a phone's exposure does not hunt, the stripes are lit for what the object reads
  under that grey (a white bowl that clipped at stripe level 150 read cleanly at 50), and a
  pixel keeps the finest stripes it could read where light blurs the rest. On the rig the
  room scan gave a small white bowl about 30 readings; a close-up gave it hundreds.
- **A scan says where it could not read, and why.** Areas of the camera's picture that were
  clipped to white, or whose fine stripes blurred (a hollow, a gloss), are named on the scan's
  result, in `scan.toml`, in the log and in the lab's state, each with what to do about it.
- **Where the room steps back.** A scan now marks the edges of things that stand in front of
  what is behind them (`/lab/scan/<id>/steps.png`), and each found surface says how much of
  its outline runs along such a step. Light meant for an object that falls past its front
  edge lands somewhere else in the room; a shape should stop there.
- **The closed loop for curves.** `POST /lab/outline_check` draws an outline on the wall as a
  thin line on grey, photographs it with and without, finds the object's real edge and
  measures the line against it all the way round, then answers with the outline put right.
  It finds the edge in its own grey photo, so a camera that moved since the scan is not
  read as a miss; it gives no number where the object is over-exposed (a line on white
  blooms) and says which part of an outline is only the projector's own frame.

- **Outlines of any shape.** `lumap_vision::outline` moves a rough outline onto an object's
  real edge and can be told which way the brightness steps there (a white bowl's edge goes
  from bright to dark leaving it; the cloth beside it does not), and measures a projected
  outline against the edge it was meant for all the way round, with the nudge that puts it
  right. The lab's `outline_surface` action adds a surface for an outline in one step: a
  quad over its bounding box with the outline as its window.

- **A Claude skill that makes shows.** `.claude/skills/lumap-show/` teaches Claude Code to make a
  show on the real rig through `lumap --lab`: check the camera, scan, fit surfaces to the real
  edges of objects (flat faces and round ones such as a bowl), prove the fit with projected
  outlines, then either let the show maker build it or render a designed film in projector
  space, time it to the music, cue it and go live. Documentation only, with tested Python
  helpers (standard library, Pillow, ffmpeg) to copy into a run. Tried on the rig with a small
  white bowl: it adds a close-up stripe scan of one object (dim stripes, grey around them, so a
  bright object neither clips nor sends the phone's exposure wandering), outline snapping for
  any shape, a curved camera-to-projector map, a point-by-point wall check for curved edges, a
  finder for light that escapes past an object, and a whole surface written from an outline.
  Then with a film that tells a story over thirteen surfaces of a room: it adds drawing every
  surface flat as its own picture, squared to the object from its own edges' vanishing points
  so words and horizons sit level and circles look round from the seats, one picture across
  neighbouring surfaces, a layer in the audience's view for things that cross the room,
  characters drawn from shapes, and a score synthesised to the film's own clock. The wall
  check now measures how far the camera has drifted since the scan and straightens a side
  that landed slanted, and the close-up scan keeps what a bright object can still read.
- **The show maker.** *Make the show* on Show builds a whole show from what is mapped: a stack
  of looks on every surface, effects that follow the real room on a scanned projector, and a cue
  list that runs itself from GO and ends in the dark. With music it is a choreography: lumap
  listens to every song for its tempo, bars and loud passages, changes scene on the first beat
  of a phrase, fades slowly through quiet stretches, cuts fast and hits every bar with light in
  the loud ones, and runs looks that pulse at the song's tempo. Making it again replaces it and
  leaves your own surfaces, content and cues alone; it is one undo step.
- **Music.** A show has a soundtrack: songs in playing order on the Music card, crossfading
  into each other. GO on the first cue starts it, and it follows the cue list from there. The
  cues wait when a song is heard later than it was asked for, so pictures stay on the beat.
  Songs play through `ffplay` (beside the ffmpeg lumap uses; the installer now ships it). The
  check before going live names a song whose file has gone and a missing player.
- **Cues that follow on.** A cue can send the next one by itself, a set time after its own GO
  (*Then go on by itself*). A run of them is a timeline: cards show when each cue goes, a clock
  under GO shows where the show is, *Stop show* (and `/cue/stop`) stops cues and music together,
  and a list whose last cue follows on loops. Follow-ons go at the time they were due, so a long
  list does not drift from its music.
- The lab can add songs, make the show, stop it and take it out again (`add_songs`,
  `make_show`, `stop_show`, `clear_show`); its state gains `music` and `run`.
- **Recordings carry the show's music.** When a recording stops, the music the show played
  while it was filmed is laid under the pictures: the soundtrack's own files, in the order and
  with the crossfades that were heard, silent where nothing played, placed by when the music
  started, stopped and moved on the recording's clock and as late as the camera's pictures are,
  so sound and picture agree. The pictures are copied, not encoded again; the sound is AAC. It
  happens on a thread of its own while the recording finishes (the pill says *adding the
  music*), and the file gets its sound under the same name only once the new file is complete.
  If it fails, the silent video is kept and the result says why; a recording with no music is
  left as it is. Closing lumap waits for it for up to two minutes. The lab's `recording` state
  gains `adding_sound`, and `sound` and `sound_problem` in `last`.
- **Record the show through the camera.** *Record the show* on the Show step, `R`, the phone
  remote's button and OSC (`/record/start`, `/record/stop`, `/record/toggle`, `/record/active`
  with feedback) film the wall through the show's camera into `recordings` beside the show:
  H.264 at 30 pictures a second. *Record every show* starts with going live and ends
  with the show, and adds a line to the check before going live. The recorder shares the
  camera's one picture with scans and camera content, writes on a thread of its own so a busy
  computer costs film and never the show, runs on after the stop for as long as the camera
  lags, follows a camera that drops out and comes back, stops itself before a disk is full
  and goes on once in the Videos folder when its own folder fails. The file plays however the
  recording ends (crash, power cut, forced quit), and the next recording finishes such
  leftovers. In show mode `R` stops only when pressed twice. The lab has
  `{"do":"recording","on":true}` and a `recording` block in its state.
- **The scan stage.** The scan sheet is rebuilt to show what lumap learns as it learns it. The
  camera's live picture carries the projector's own pixel grid, draped over the real wall and
  doubling with every stripe pair read; beside it the wall develops like a photograph from the
  projector's point of view. Point at a spot in either picture to see where it is in the other.
  Under them: how exactly every pixel is placed so far, a ladder of the patterns filled by how
  clearly the camera read each stripe size, what the camera is doing with the pattern that is
  up and how far it runs behind, and the room's light. The blocky rainbow map and the progress
  bar are gone.
- **Aiming with a live outline.** When the camera's view would spoil the scan, the projection's
  outline now follows the camera as it is moved, with a bar and an arrow on each side the
  projection runs off and a frame to fill when it is too small. Once the view has looked right
  for a second and a half the scan checks again by itself.
- **The reveal.** When a scan lands, the scanned projectors draw what it found on the real wall
  for a few seconds: a line of light crosses it and leaves the room's edges glowing where they
  are, and the found surfaces' outlines draw on. *Show it on the wall* plays it again. The
  results show the same picture, with everything standing off the wall shaded by how far it
  stands off. The lab's state gains `scan_story` (stage, precision, stripe pairs).
- **Straight screen.** After a scan, *Straight screen* in Map adds the biggest screen that looks
  upright and rectangular from where the camera stood, however the projector leans: the whole
  picture squared up, or only wall with nothing standing in front of it. One click instead of
  dragging four corners. The lab has it as `straight_screen`.
- **Scans cope with a phone camera over Wi-Fi.** The scan measures how late the camera's picture
  arrives and how unevenly, and waits accordingly. A stripe pair photographed before a late
  frame arrived is noticed (it has no contrast) and photographed again. The scan sheet says
  when the camera runs behind.
- **A slow camera is not called blind.** A phone running seconds behind used to fail the scan
  with "could not prove the light reaches the camera", or pass it with a black photo that still
  showed white and so gave nonsense framing advice. Black now gets ten seconds to show, the
  wait is generous until the camera's unevenness is known, and the phone's exposure settling
  after white is no longer taken for black arriving: what the projector lit has to dim more
  than the rest of the picture.
- **A camera that freezes or runs seconds behind still scans true.** On a busy computer a
  phone's stream stops for seconds at a time and then runs behind, and a stripe pattern
  photographed once "the usual delay" had passed showed the pattern before it. Stripes are
  now watched at the camera's own resolution, where even the fine ones flip whole pixels, and a
  pattern is photographed once the camera is seen to show it; one that is sure to show is
  waited for (up to twenty seconds) instead of timed. On a real rig 29 of 46 patterns used to
  go by the clock; in the simulated scan through a feed that freezes for six seconds and runs
  up to seven behind, every stripe the camera resolves is now seen arriving and the map is as
  true as through a steady camera. Stripes that differ by more than white and black did mean
  those two photos were taken late: they are taken again instead of spoiling the whole scan.
- **The projectors stay on.** While a projector window is open or the show is live, lumap holds
  the computer's displays on. Before, a show that ran on cues, OSC, MIDI or the phone remote
  with nobody touching the keyboard went dark when the system's "turn off the display" minutes
  ran out, and the computer then locked: twenty minutes into an unattended run on the test rig.
  The hold ends when the last projector window closes, and by itself if lumap stops. Windows
  and macOS; on Linux, turn screen blanking off for the show (the log says so).
- **A camera that drops out no longer drags the editor down.** With the show's camera locked,
  unplugged or off the network, every frame tried to open it again and each try held the whole
  app for most of a second: the editor, and the projectors it draws, ran at about one frame a
  second. Every attempt now runs on a thread of its own, the first at once and the next after
  2, 4 and then every 8 seconds, so nothing stalls. The preview says why the camera did
  not start and that lumap keeps trying, and the picture comes back by itself when the camera
  does. A camera that stops while in use keeps its last picture and is started again the same
  way, and what tracks people with it carries on with the new stream.
- **A camera twenty seconds behind still scans.** A hot phone streamed to a computer busy with
  other work was measured 16 to 24 seconds behind on the test rig. The scan photographed white
  after three seconds and gave black ten, so both photos showed whatever was on the wall before,
  and three tries later it failed with "could not prove that wall's light reaches the camera".
  Each projector now starts black, and its white photo is taken only once the camera shows
  light coming on (up to 30 s). The black waits for a phone's loading screen to become the
  room first, and a camera that froze through it and so never shows white arriving gets black
  again, held until it shows the light go out. Black then gets twice the delay white needed,
  and a stripe pattern that is sure to show gets two and a half times it. The scan sheet says when it is
  waiting for the camera to show the wall lit. Such a scan takes minutes, not seconds, and
  comes out as true as any other. A camera that never shows the light is told apart from one
  that sends a blank picture, and the message says which.
- **A phone that sends no picture is opened afresh, and lumap says so.** A phone streamed as a
  webcam whose camera stopped (too hot, taken by another app) went on sending plain black for
  as long as lumap kept the stream open, six minutes on the test rig, though opening it again
  showed the room at once; another time it sent its crossed-out phone sign, and the camera
  card showed that with a pill saying "on". Eight seconds of black, or of a small drawing on
  black, now ends the stream, and lumap opens it again by itself: after 8, 16, 32 and then
  every 60 seconds. A sign is left up for at least 30: a spinner is a phone still connecting,
  which took far longer than eight seconds on a busy computer, and opening the stream afresh
  made it start again. Until a picture arrives the card says the camera is sending no picture
  and what to check on the phone. A dark room is not taken for this (a sensor's picture is
  never that black), and a scan, which turns its projector black on purpose, keeps its stream.
  Camera content in a show carries on with the new stream when its camera is started again;
  it used to keep the last picture of the old one until the show was reloaded.
- **A phone that is slow to start is given the time.** On a computer busy with other work the
  phone took more than ten seconds to start, which was all a camera got: lumap stopped it and
  started it again from nothing, and a scan gave up after twenty seconds with "the camera is
  taking too long to start", twice in a row on the test rig. A camera now has thirty seconds
  to answer (one that refuses outright still says so at once, and opening holds up nothing
  else), one that stays silent is not tried again at other sizes, and a scan waits 45 seconds
  for a camera that is still starting.
- **A locked phone no longer costs a scan ninety seconds.** A phone that has locked itself
  sends a padlock on black in place of the room, and a spinner while it connects. The scan
  took the padlock for a room too dark to tell, lit the wall, waited thirty seconds for white,
  thirty more for black, and only then said the picture was blank: 92 seconds on the test rig.
  No room looks like a drawing on exact black, so the scan now knows a sign when it sees one
  before a projector's first pattern: it lights nothing, the sheet says to unlock the phone,
  and the scan carries on by itself the moment the room is back. A sign that stays half a
  minute stops the scan with what to do. Plain black can also be a camera in a dark room, so
  for that the wall is still lit and white waited for; but a picture still black through and
  through after thirty seconds of white has no camera behind it, and the scan says so then
  instead of lighting the wall a second time.
- **Scans wait out a phone's paused screen.** A picture that goes blank during the stripes no
  longer fails the scan with "could not prove the light reaches the camera": the scan waits
  for the room to come back and carries on, and says what to do if it never does.
- **Scan numbers in the log.** Each projector's scan logs how long it took, the camera's delay,
  and how many patterns were photographed on the clock, never held still or were re-shot.

### Changed

- Looks nobody is looking at rest. A generator or room effect on a surface that is hidden or
  fully transparent is no longer drawn every frame (the Content step still draws them all for
  its thumbnails), so a show with dozens of looks stacked on a surface costs what is lit.
- Looks draw faster. A generator's rows are shared between up to four threads, and the stars
  look, which took a tenth of a second a frame and a whole show down to six frames a second
  whenever it was lit, now draws the same picture star by star in two milliseconds. A test
  holds every look to within ten times what the others cost.
- A show that runs slow says why. Under 24 frames a second in show mode the log says how long
  a frame takes, how much of it lumap worked and on what (the show, the camera, upkeep, the
  panels, the projector windows) and how much it waited for the graphics card or a display,
  and says when the show is back. The lab's state has the same figures as `pace`.

### Fixed

- **A film nothing shows costs nothing.** Every video was decoded every frame, shown or not, so
  an ambient scene with fifteen films (two to four on the wall at a time) took the editor from
  60 frames a second to 4-8, and each unseen film kept warning that it was behind. Now a film
  nothing shows is not decoded, keeps its last picture and never says it is behind; after two
  seconds away its ffmpeg is ended. Shown again, it starts where its clock says it is (a
  looping film wrapped into its loop) instead of playing through the time it was away; a
  paused film stays where it was, and one that blinks off and on goes on from its queue.

- A few scan messages (washed out by daylight, and three Map hints) had runs of spaces in the
  middle of a sentence.

- **The lab never answers `ok` for what it did not do.** While the show is live, an action
  that would edit it (a surface, a cue, the music, undo, a pattern over the show) is refused
  with the reason, by one rule that names every action; before, most of them answered `ok`
  and did nothing, and `add_surface` on a live show with no content crashed lumap. A value
  set live goes through the same path as OSC. Selecting a cue picks it in the cue list (it
  used to clear the selection), a wrong name is an error, undo and redo say when there was
  nothing to do, and opening a show that is not there is an error, not `ok`.

- **A finished scan no longer blocks the lab's checks.** A close-up, projector check or outline
  check waited for the scan sheet to be closed; now only a running scan holds them off. A
  check has the wall to itself: a scan, another check or a test pattern asked for meanwhile is
  refused until it is done. A lab re-align goes on by itself past camera advice, as a lab scan
  does, and `POST /lab/record` refuses more than the 120 s it records.

- **Every control has an accessible name.** The tint and colour pickers, the corner fields,
  the curve patches, the blend curves and each surface's show/hide box were unnamed, which
  breaks the lab's clicks by name and screen readers. A test now walks the editor and fails
  on any control without one, and another runs every lab action on an empty show, the demo
  and a live show.

- A camera test no longer fails on a busy computer: it waits for the search for cameras it
  started to finish instead of assuming it already had.

- **Scanning in daylight.** A scan no longer stops at white with "The camera did not see
  the light go on and off" in a daylit room: white is also found by the light it adds where
  the projector lands, which the room's own detail and a phone turning its exposure down can
  hide from the shape test.

- **Washed out by daylight, said plainly.** Before the stripes start, the scan says what
  share of the projection the room's light washes out (pale paint in a sunny room, which the
  projector brightens by a few levels), with "close the curtains or scan after dark, or scan
  anyway"; afterwards such areas are named `washed` among the scan's troubles, with the same
  advice first on the result, where they used to be called blurred. The lab's state has
  `scan_running` and `scan_outcome`. `POST /lab/closeup` with `"slow": true` reads such an area
  after all: full-brightness stripes, each photo a median of 7 frames, and a lower floor.

- **Coarse readings no longer count as fine.** A camera pixel that read only the coarse
  stripes is kept with the width of the band it read (saved in the map's file); where a
  projector pixel has finer readings, the coarse ones that piled onto it are left out.
  Thousands of such pixels could pull one projector pixel's place far off.

- **A projector's picture while the editor is minimised.** `GET /lab/projector/<id>.png` is
  drawn by the reference renderer when the window cannot be photographed, instead of a 504.

- **A phone that opens with no picture.** A lab photo starts the camera afresh once before
  answering 503; during a show a photo is one frame, taken at once.

- The aim check no longer says something is blocking the projection when a black wardrobe
  or an open doorway is simply sending no light back; it says what it sees and that the
  scan reads round dark things. A scan the lab starts does not stop for such advice (nobody
  is at the screen to answer it) and reports it as `warnings` when it is done, where it used
  to answer `ok: false` for a scan that went on to be stored.

- The thin bright line along the top of a projection is gone. A projector window is made
  without a frame and goes fullscreen a moment later; the windowing library gave the
  frameless window a drop shadow and moved its picture down one pixel to make room, so the
  top row of the projector showed the desktop and the bottom row of the show was lost. The
  window is now told again that it has no frame once it is fullscreen.
- Opening a show that names no camera keeps the camera in use. It used to fall to the first
  camera in the list (on a laptop the one in its lid), so a show opened through the lab was
  watched by the wrong camera without a word.
- A scan that a show names and that cannot be read says so: a warning in the log, and
  `{"error": ...}` (or `{"loading": true}`) for that projector in the lab's state, where it
  used to read as no scan at all.
- A lab photo leaves out frames that are a sign and frames taken while the camera's exposure
  is still moving; on the rig two photos in twenty-four were a spinner or half-way through an
  exposure change even after eight seconds of settling.

- lumap comes back when the graphics card stops answering. A driver can take its device away
  from a running program (a hung driver, a display that reconnects); the next picture then
  panicked inside the graphics library and lumap vanished, projector windows and all. It
  happened on the rig with a projector window open on the Setup step. lumap now starts
  itself again with the same show, the same projector windows and show mode if it was on,
  takes unsaved edits from the autosave, and says what happened. At most once a minute, so a
  card that is truly gone does not become a loop. A running cue list is not resumed: press GO.

- A lab photo waits for a camera it had to start. Outside a scan nothing holds the camera
  open, so `GET /lab/camera.png` often opened it and photographed the black and the loading
  spinner a phone sends while it connects: a working camera looked asleep, and an hour of rig
  time went on waking a phone that was awake. The settle time now counts from the camera's
  first picture of the room, and a camera that never sends one is answered with 503 and why.

- A film stays in step with the show. A video only ever played its next picture, so on a
  busy computer, where the decoder could not keep up, it ran slow for the rest of the show
  while the music went on: seen on a real rig as a film at half speed that never reached its
  ending. A film that is more than half a second behind and not catching up now jumps to
  where its clock is: the picture holds for a moment and is in step again. The log says when,
  and `behind` for each entry of `content` in `/lab/state` says how late a picture is.
- The scan's live picture draws its grid through the cells a stripe's edge runs through. Such
  a cell could not say which side of the edge it was on and stopped reading, which left gaps
  in the lines and hatching along every stripe. It now takes the side it leans to and reads
  on: with a Gray code both sides agree on every finer stripe.

- **Opening a camera never freezes the editor.** The first attempt to open a camera ran where
  the editor and every projector window are drawn: most of a second to fail, up to ten for a
  phone that does not answer, with nothing moving meanwhile. Every attempt now runs on a thread
  of its own. The Setup preview and the drawing webcam say *Starting the camera* until the
  picture arrives, and the lab's camera photo waits for it. A scan started before its camera is
  ready waits too, twenty seconds at most (long enough to unlock a phone), with the reason on
  the scan sheet, and says why if the camera never starts; it used to stop on its first frame
  with "not available".
- **The Show step leaves the camera off until something on screen needs it.** The Camera card
  asked for the camera for as long as the Show step was open, scrolled out of view or not, on
  shows with no zones and nothing mapped to the camera: the phone streamed with its light on
  for nothing, and took frames the show needs on a busy laptop. The picture now asks only while
  it is in view. Zones are watched while their meters are in view or something is mapped to
  them; once the card had been opened with a zone, they used to keep the camera on for the rest
  of the session, on every step.
- **A show with a camera as content opens at once, and the camera comes back by itself.** A
  camera used as content was opened where the editor and every projector window are drawn, when
  the show loaded and again each time any content was added, removed or changed: a phone that
  takes seconds to answer froze everything for as long. One that did not open on that single
  try showed the magenta "missing" pattern until the show was reopened. Camera content now
  starts its camera on a thread of its own and is black until the first picture arrives. A
  camera that will not open, or that drops out mid-show, is tried again after 2, 4 and then
  every 8 seconds, as the editor's own camera is, and the surface keeps its last picture
  meanwhile. The content panel says when the camera is starting and why it is away. Changing
  other content no longer restarts a camera that is running.
- **Camera content shows the camera the show chose.** Content from the *Camera* tile showed the
  first camera the system lists, whatever camera was chosen in Setup: on a laptop with its own
  webcam and a phone as the show's camera, the laptop's. It now shows the show's camera, and
  follows within a few frames when another is chosen.
- **Looking for cameras never freezes the editor.** Listing the cameras (one ffmpeg run, the
  first time a camera card is shown and on *Refresh*) happened where the editor is drawn. It
  now runs on a thread of its own: the camera cards say *Looking for cameras* until the list
  arrives, and *Refresh* keeps the list it has until the new one is in. A scan asked for in
  that moment, by a show that has not chosen a camera, says "Still looking for cameras"
  instead of "There is no camera"; the lab's `camera.json` has `looking`.
- **The ffmpeg path setting reaches the camera.** The cameras kept the ffmpeg found when lumap
  started, before the saved path was applied, so a path set in the settings was used for videos
  and not for cameras. The camera now finds ffmpeg each time it runs it.
- **Two cameras run side by side.** A show that draws with a desk webcam while another camera
  watches the wall had the two push each other out, each opened again every frame. Each camera
  now keeps its own stream, and one that is slow to open no longer holds up the other.
- **Moving pictures beside the projection cannot hold a scan up.** Once the projection is found,
  only the part of the picture the projector lights is watched for stripes arriving and holding
  still, so a television or someone walking past elsewhere in the camera's view no longer keeps
  a pattern waiting for its timeout.
- **The scan's outline of the projection ignores stray light.** A television or a glint that
  changed between the white and black photos is no longer boxed in with the projection.
- **"Cut off at the left" when the bottom was cut off.** The scan result names the projector
  edge the camera misses the most, and ignores a single unread corner pixel.

- **Backspace and Delete work in text fields again.** Shortcuts no longer take keys from a
  field you are typing in (Backspace, Delete, Ctrl+Z, letters, digits).
- **Ctrl+Shift+Z redoes and Ctrl+Shift+S saves as.** Both used to act as their plain-Ctrl
  versions.
- **Show mode is locked.** Delete no longer closes a live projector window, and `I`, Ctrl+D
  and the other editing keys do nothing while the show runs. `B` now blacks out a live show,
  and `F10` only goes live: leaving still takes Escape twice.
- **GO stops at the last cue** instead of starting the list again; GO a cue by name to go back.
- **No more NaN shows.** OSC, MIDI, cues and the remote refuse values that are not finite
  numbers, which used to black out the show while the controls still read 1.0. Layer order is
  kept within ±100 000. `lumap validate` reports a non-finite value in a file or a cue.
- **The phone remote is safer.** It refuses POSTs that are not JSON or that a browser marks as
  coming from another site, so a web page on the show computer cannot drive the show. Cue and
  layer names are shown as text, never as markup.
- **The top bar fits.** At the default window size the controls on the right covered the
  *4 Show* tab; when they do not fit beside the steps they now take a row of their own.
- **The saved OSC port is used at launch.** `--osc-port` overrides it for one run.
- **OSC, the phone remote and MIDI keep running when you open or start another show.** OSC used
  to stop and could not restart until lumap was closed, because the old port stayed taken.
- **The lab wakes the editor** for each request, so it no longer times out while the editor is
  idle. Its token is no longer written to the log, and its *demo* action opens the demo.
- **The Windows installer builds again.** The pinned ffmpeg download had been deleted upstream,
  so the installer could not be built. It now pins the 8.1 build of 31 October 2026
  (`n8.1.3-27`, two commits after the old one), one of the month-end builds that are kept for
  two years.
- **The JSON library is past two security advisories.** `serde_json` goes from 1.0.154 to
  1.0.157 (RUSTSEC-2026-0649 and RUSTSEC-2026-0650). The phone remote and the lab read JSON
  from the network, into fixed shapes that neither advisory describes; the update is what
  keeps the advisory check green.
- **No more black squares where the scan could not read.** A room view (and the scan's photo in
  projector pixels) showed random black squares wherever the camera missed the stripes: gloss,
  blur, clipped highlights, shadow. The scan's camera-to-projector map now fills a gap inside
  what the camera read from the readings around it, through the plane they lie on, and never
  across a depth step: where the readings round a gap are two surfaces, each gap pixel takes the
  nearer one. Gaps up to about 80 camera pixels across are filled; the dark round the projection
  stays empty. Filled values are marked, and squaring a surface or fitting a face uses real
  readings only.
- **A room view no longer smears content over wall the camera never saw.** The projector map
  now also marks the projector pixels it only guessed: those landing where the camera never
  looked (wall behind a box, the projector's own shadow), apart from gaps the camera saw but
  could not read. A room view leaves the guessed ones out, instead of drawing them squeezed or
  stretched.

## Older releases

Versions 0.7.1 and earlier are in [docs/changelog-archive.md](docs/changelog-archive.md).

[Unreleased]: https://github.com/tochi-mba/lumap/compare/v0.14.0...HEAD
[0.14.0]: https://github.com/tochi-mba/lumap/compare/v0.13.0...v0.14.0
[0.8.0]: https://github.com/tochi-mba/lumap/compare/v0.7.1...v0.8.0
