# Changelog

All notable changes to lumap, a REX Technologies product, are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- The lab's `game` action starts any built-in game by its name (`{"do": "game", "builtin": "Light Chase"}`), and the state says which one runs.
- A new room game, Echo the Room: three to six of your surfaces flash in a growing sequence, each with its own note and rumble, and you play it back. It runs from its own tile in the Game Mode card, from the command palette and by name (`echo_the_room`).
- A new room game, Cool Wall (`cool_wall`): your surfaces heat up from amber to red, and you get to a cool one before the surge strikes. The light bar and the rumble tell how hot it is under you. With two controllers the last one standing wins.
- A new room game, Paint the Room (`paint_the_room`): your brush floods the surface it is on, and whoever holds the most wall after a minute wins, against the computer or a second controller.
- A new room game, Beat Catch (`beat_catch`): notes fall down your surfaces and land on the beat of the song that plays. Be there to catch them, press on the beat for double. With no listened song it ticks a beat of its own.
- A new room game, Mote Fetch (`mote_fetch`): throw a ball of light onto the tops of your surfaces, and Mote runs along the ledges and brings it back. The score is fetches in a row.
- *Steer with the camera*, a switch on the Game Mode card: a hand or a small bright light the camera sees plays the built-in games. Before, the camera opened for every game without asking, and a hand never steered one.
- The camera's hand or light, the preview wall and the phone remote (*Up and down*, **Up**, **Down**) move a game's cursor up and down too, not only across. The phone shows each game's own name and score.
- A game says when your room has too few surfaces for it (it splits the biggest) or more than it can use.
- Every user guide can be read on the website, with a list of all pages beside it: <https://tochi-mba.github.io/lumap/docs.html>. `cargo xtask docs` makes the pages from `docs/`.
- The website's docs have a search on every page that opens the very heading, a list of what is on the page, a link for every heading, and pages to read next. They print on white and work with the keyboard alone.
- A page for each release says what is new in plain words. Settings links to the one for your version, and every docs page has a link to say that something on it is wrong.
- Keyboard shortcuts, OSC addresses and the command line each have a page written from the code (`docs/reference/`), so they are always what the app does. `lumap <command> --help` ends with an example of every command.
- An action camera can be asked to film darker or brighter than it chooses (*Exposure of (id)* on its card, two stops either way), for a projected picture that comes out burnt white. The card shows what the camera says it uses. Not tried on a real camera yet.
- An action camera's card says what its live picture costs before it is asked for (one picture each time the camera is switched on), that leaving its Wi-Fi ends it, when the camera cannot be reached, and when it *needs restarting* (its battery out and in). The go-live check and the lab tell that apart from a camera that is only late.
- The phone remote's QR code opens an `https` page, so *Hold to talk* and the light sensor can work on a phone. The phone warns once about the certificate lumap made itself; the plain link stands under the QR code for a phone that will not go past that, and is what the QR code shows when the secure address cannot open.
- *Eye-safe beam dimming*: a second camera turns a projector's light off where it sees somebody in the beam, and all of it when the camera stops, freezes or was turned since its scan. It is as late as the camera is and is not a safety device.
- *Mix in linear light*, a switch in a projector's *Colour & white balance* (`/output/<id>/linear_light`): layers add up the way light does, so a crossfade does not dip and soft edges and added layers keep their colour. It is off until you switch it on, because see-through layers come out brighter. Not yet judged on a real wall.
- The walkaround's room map shows depth: from two scans made from different places lumap works out where the cameras stood, their focal lengths and lens bend, and how far each part of the room stands off the wall. It does so whatever keystone or screen fit the projector uses, which squash its picture and make it lean. A flat wall, two scans from one spot or too little in common are said to be not known, with the reason, and no depth is made up. There is no scale in metres, because a scan cannot measure one.
- A surface's inspector says under *Verify & refine* what its projector shows that does not fit the scanned wall (light across a step or into a blend's edge, glare on pale paint, lines too thin for the focus), as the Go live check does.
- After a scan with two cameras, a place they disagree about is read again close up with the other unsure places.
- A wall widget's settings suggest flat, sharp bands of wall for its words, as a clock's and a notification's do.
- Any number of controllers can stand in the room as lamps while any number of others are played with. *Use as a lamp* on a controller's card makes it one, *Play with it* picks it up again, and *Locate all lamps* lights one at a time and finds each with the camera. Every lamp has its own place, colour, brightness and buzz, and the room effects, the arcs and the Simulated Wall follow them all. A show with one lamp opens with it where it stood.
- A card for every controller: its light, its name, player or lamp, battery, and whether it is located. Press a button on one and its card lights up; click the name to give it one of its own ("Shelf"), which stays with the controller. One that is switched off is listed under *Not here now* with the part it comes back to.
- A lamp whose light lumap cannot reach, or that the camera does not see, is placed with a click on the wall picture (*Place it by hand*). One that was moved says so and offers *Locate again*, one with a low battery says so before it goes out, and an Xbox controller that may have changed places is asked about (*Is this still Shelf?*).
- A built-in game waits for a player whose controller ran flat or went out of reach: it holds still, says who is missing on the wall, and goes on three seconds after they are back, or without them (*Play without Pad 2*, Cross held for a second on another controller, or after five seconds in a show).
- *Goes at* on a selected cue of a show that runs itself sets its time from the start of the show.
- *Wait here for GO* in a cue's right-click menu stops a show that runs itself at the end of that scene, and holds its song there too. GO runs both on from that moment, and every later cue keeps its place in the music.
- `/game/lamp/<number>/rgb`, `/brightness`, `/rumble` and `/follow` set one lamp over OSC, `stage.json` lists every lamp, and `POST /lab/locate_controller` takes `{"pad": "<name>"}`.

### Changed

- What the lab does goes by the rules of the buttons, the keys, the phone and OSC: its `go` keeps to the GO guard and starts the countdown before a show (the answer says how long), a game does not start over a running show, and a command's address such as `/cue/stop` works in `param`. `POST /lab/preview_clip` and `/lab/locate_controller` wait as long as a scan for their answer, where they gave up after 30 seconds while the wall went on.
- Storing, deleting, moving, copying or retiming one cue of a show that runs itself leaves every other cue where it was in the music, and the status bar says so. *Store this look* put a cue that waited for GO in second place, so the show stopped there while the song played on; deleting or copying one moved all the cues after it off the beat. While the show plays or is paused the look is stored where the show is, on the bar.
- Nothing is selected after *Make the show*, so a look is not stored into it by accident.
- A show made, or songs read, while another show is on waits until that is over, and the Show maker card and the status bar say so. Rebuilding one song's cues lets a show that plays go on from the same moment.
- The looks with a pulse in a made show (the disco floor, the edge chase, the radar) change on the song's own beats: after a GO, a scrub or a pause, and when the song is heard late. They ran at its tempo but beside its beat. *Keep the song's beat* in a look's settings (`/source/<id>/beats_per_cycle`) does the same for your own. The contour map, Bauhaus, screen and laser looks of a made show move with the music. Make the show again to have this in a show you have.
- GO and **Back** move by part of the show: they pass over the hits of a made show, *Next* names the next part and when it comes, and Back goes to the start of the part first when it has run for more than two seconds. A song that plays is moved there without a gap; it used to be opened again at every GO.
- There is a player seat for every controller, where there were four. Each player's light has the colour they have on the wall, and PlayStation controllers past the fourth keep their own light and rumble.
- lumap is now free for personal and other non-commercial use, under the PolyForm Noncommercial License 1.0.0; making money with it needs a commercial licence from REX Technologies. Versions up to 0.14.0 were released under MIT OR Apache-2.0 and stay so. The installer shows the licence.
- The command that stops a built-in game is called *Stop the room game*: it said *Stop Room Breaker* whichever game ran.
- The manual is many short pages now, one for each job, in the order of the app's workspaces: Get started, Rig, Design, Ambient, Interactive, Perform, Reference and Developers. Old links still land on a page that says where the text went.
- The whole-room view and the companion's view of the wall take the projectors' pictures from the graphics card instead of drawing them again on the processor.
- A projector's picture is drawn once however many places show it: the canvas, the stage and the monitors use what its window already drew, and a still scene is not drawn or blurred again at all.
- Pictures, masks and effects nothing shows any more leave the graphics card after about twenty seconds, so a long session no longer fills its memory.
- What is recorded without being asked is one choice, *Record shows*, on the Recording card and in Settings: *Never*, *Ticked in the playlist* (as before, the default) or *Every live show* (what *Record every show* was). *Every live show* now films a playlist too, from going live until the show is left, and *Never* also holds for shows ticked in the playlist.

### Fixed

- The lab no longer locks itself out. A scan it started that cannot see the projector's light holds nothing else up, can be answered with `scan_control`, keeps its sheet open for whoever is at the screen, and gives the wall back by itself after two minutes; the caret its own typing left and a dialog its own click opened no longer count as a person at work; and what a person left open stops counting two minutes after they have gone.
- A scan that waits for the camera to be put right stops when the show goes live: its white light stayed on the projector.
- Renaming a surface by a command works in show mode while no show runs, as the command always said.
- Deleting or undoing cues while a show plays no longer loses the show's place: the live cue stays the live one wherever it is in the list, and the next goes when it was due.
- The scrub to a place after a hit of light shows the look of that scene. It showed the scene the show came from, with the flash over it.
- A hit of light no longer stops a look that is still fading in half way.
- Deleting the last cue of a show that ends no longer makes it start over.
- Going live while lumap still listens to the music no longer stops the show and its song in front of people when the listening is done, and songs that were still being read then are no longer lost while the status bar says they were added.
- The phone's "Hold on wall" did the opposite: it took the ambient scene off the wall and kept it away. It now reads "Keep the scene off", and "Let the scene come back" while it is kept off.
- Uninstalling asks before it deletes your saved rooms. The question spoke of "settings and recent-file list" only, and a Yes also deleted the saved rooms and a show not saved yet.
- A followed hand is where the hand is. The fingertips were read from the wrong answer of the hand model and all landed on the corner of a box round the palm, so painting, *Edit on the wall* and the gestures missed or misfired. The models are now shown the picture in its own shape and colours, with the hand upright, the palm finder's coarse places are read in their right order, and the model's own "this is not a hand" counts.
- An automation on a camera zone or a hand gesture fires. It only heard of zones and gestures that were also tied to something with Camera learn, and it did not start the camera. It now hears of all of them, starts the camera while it is on, and one visit fires it once, also when somebody stands still and walks out later.
- A camera that stops or freezes lets go of what it held. A blackout held by an open hand stayed on, a fader stayed up and a brush went on painting where the hand was last seen; they now end about a second and a half after the last new picture, beside the delay the camera always has.
- A zone tied to both a fader and a button presses the button once a visit, where every move of the fader pressed it again.
- *Check alignment* no longer calls a straight edge off because a wide camera lens bends it: it straightens the picture with the lens the room scan measured.
- A player whose Xbox controller drops out keeps the seat, for 20 seconds or as long as a built-in game runs, where the next player took it at once. With seat 2 empty the next in line plays second, and a hit felt by Player 2 no longer cuts off a haptic clip.
- A built-in game keeps hearing the controllers on every page, and nothing goes on being steered by a controller that nobody reads any more.
- A controller that DS4Windows shows a second time as an Xbox one, or that is on a cable and on Bluetooth at once, is one controller in the list, and one standing in the room as a lamp never takes a player's seat.
- Opening another show no longer forgets where each controller's sticks rest, and sentences in the scan results no longer have a wide gap in the middle.
- A second controller that is only switched on no longer joins a game: it plays from its first press. A light the camera saw once no longer steers a game for ever.
- When an action camera's live picture ends, the log says how long it ran, what it carried, and whether the camera still answered.
- An action camera's picture that arrives cut short is plain grey below the cut, not filled with a made-up checkered pattern, and the log says what the first picture is made of and whether its data covers the whole of it.
- An action camera is reached through the Wi-Fi adapter its camera slot names, so two action cameras on two adapters are no longer taken for one.
- *Pull 1080p SD card clip* speaks the action camera's own card protocol, down the connection its picture uses, and says beforehand that the live picture then ends until the camera's battery has been out. An AVI clip keeps its ending. Not tried on a real camera yet.
- Words the companion speaks can no longer run as a command on the computer. They were pasted into a script in which curly quotes count as real ones, and a phone link, a program on the network or an AI's answer could send them; a sentence with a curly apostrophe also went unspoken. They are now handed over as data only.
- A guest's link to the phone remote can no longer be used to guess the PIN of the full remote without limit.
- With *Keep the room running (start with Windows)* the room's clock runs: the scenes, sunset and timed automations stayed at the hour the computer started.
- Movement on the wall is smoother: lumap waited a sixtieth of a second after each picture's work instead of counting from its start, so a show with 10 ms of work ran at 38 pictures a second and no show ever reached 60. The wall also keeps its pace while the editor is minimised.
- The drift check no longer adds most of a camera pixel of its own: with a camera coarser than the projector, a projector nobody had touched could read as moved, and *Re-align* shifted the surfaces by as much each time.
- *Look through it* shows the picture right under its button and scrolls to it, where it used to open further down, out of sight.
- The *Camera* row in the Rig panel keeps its label on one line beside a camera with a long name.
- The log no longer repeats a frozen camera on every frame, never holds a camera's name (on a phone, often a person's), and does not call a phone that is still connecting an error.
- A haptic clip saved with the show plays by name from a game or OSC (`/game/rumble clip:<name>`); before, only the presets did.
- A request the phone remote refuses from another page no longer writes the link's token to the log.
- The exported companion SDK and MCP files point at the server's address; they had the link's token in the middle of it.
- The Recording card with its takes and beat cut scrolls when it is higher than the window: *Make the beat cut* could end up below the bottom edge, and the running order with it.
- The editor's first window is whole on a laptop scaled to 125 %: it opened with the status bar under the taskbar. It now opens in the middle of its display, above the taskbar, or maximised where 1280x760 does not fit, and from then on at the size it was last given.
- *Controller located on ...* goes with the surface, the projector or the scan it was found by, and no show opens with it: a show could name a surface it never had.
- Buttons and messages name the workspaces as they are called: *Open Rig*, *Open Design*, *See them in Design*, "Scan this projector in Rig first". Some still said Setup, Map or Step 4.
- The start page reads plainly: the displays it found are named with their size and which one this screen is, the steps light up in order as they are done, and "1 projector" is no longer "1 projector(s)".
- *Create 1 projector* on the start page (and *Create 2 projectors*, and so on) makes a new show with exactly the projectors it found, each on its own display. It added them to the demo, which left two projectors on one display in a show called "Two projector demo".
- *Recover autosave?* no longer comes back at every start. **Discard** did not delete the draft of a show that was never saved, and closing with *Quit without saving* left the autosave behind. Saving one show also no longer deletes the draft of another, and an autosave on offer is never written over.
- The colour picker keeps its gradients while projector windows or the detached simulator are open. They came out blank, with a `Missing texture` warning in the log for each, every frame.
- A click is no longer lost when the pointer comes back to the very spot it left. Windows tells lumap nothing of such a return, so a second click on one button (*Open window*, then *Close window* in the same place) did nothing until the pointer moved by a pixel.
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

Versions 0.11.0 and earlier are in [docs/changelog-archive.md](docs/changelog-archive.md).

[Unreleased]: https://github.com/tochi-mba/lumap/compare/v0.14.0...HEAD
[0.14.0]: https://github.com/tochi-mba/lumap/compare/v0.13.0...v0.14.0
