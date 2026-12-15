---
id: docs-links-2-one-term-list
title: Keyword links 2 of 7: one list of 311 terms that makes the glossary, the links, the search and the app help
status: open
priority: 1
area: docs
files: [docs/reference/glossary.md, docs/nav.json, xtask/src/site_docs/mod.rs, xtask/src/site_docs/nav.rs, docs/STYLE.md]
depends: [docs-links-1-explain-every-name]
added: 2026-12-15
---
The owner's wish (2026-12-15): as on Wikipedia, a reader who does not know a word, for example
"Light Bridge", clicks it and comes to the place that explains it; "literally all keywords; the
docs must be perfect". Found by reading every page of `docs/nav.json`, What's new and the landing
page, and every name on the app's screens.

What is wrong: the glossary has 61 words typed by hand; the docs and the app use 311. 33 of
its 61 entries lead nowhere, and six lead to the wrong page: Stage view (to the shortcuts, should be
rig/stage-view.md), pin (to the camera, design/picking-surfaces.md), scan (rig/scan.md), display
(rig/projectors.md), companion (to the developers' page, interactive/companion.md), Ambient. No
reader page links to the glossary. 43 more terms have an explanation that does not answer "what is it and
why would I want it".

What to do: `docs/terms.json` is the one list. For each term: `name`, `also` (other spellings),
`how` (N, W or H, below), `goes_to` (page#heading), `group`, and `says` (one or two sentences, plain
words, no link inside). `cargo xtask docs` makes `docs/reference/glossary.md` from it, the way
`made_from` in `docs/nav.json` marks the pages the code writes; every entry ends with "More about
it: <page>" when `goes_to` is not the glossary itself. Keep the old heading ids
(`glossary.html#cue`), since the app and other pages may link to them.

How a term may be linked by the generator (docs-links-3):
- N: only with exactly these capitals (Light Bridge, GO, Mote).
- W: any capitals, whole words, also the plural.
- H: an ordinary word (window, look, display, piece, master, stage, fade, take). Never linked by
  the generator; a writer links it by hand to `../reference/glossary.md#...` where a reader needs
  it, and that link gets the same look and preview.

Tests: the list parses; each `goes_to` exists; no spelling belongs to two terms; `says` is at most
two sentences and 45 words (longer ones below are cut when they go in); the glossary in git equals
the one made. docs/STYLE.md says how to add a term, in three lines.

The whole list: name = other spellings | how | goes to | sentence (only where today's explanation is
weak; for the others take the glossary's or the page's own first sentence; for the names explained
nowhere take docs-links-1-explain-every-name). "names of looks" stands for one entry per look, its
sentence the look's own line in crates/lumap-core/src/looks.rs.

The lamp and the room between shows
- Light Bridge | N | ambient/room-lamp.md#light-bridge
- Follow Show | N | ambient/room-lamp.md#what-the-controller-light-does
- Ambient Glow | N | ambient/room-lamp.md#what-the-controller-light-does
- Lamp Off | N | ambient/room-lamp.md#what-the-controller-light-does
- Controller Lamp | N | ambient/room-lamp.md#what-the-controller-light-does
- Solar Sun = Fixed shade | N | ambient/room-lamp.md#what-the-controller-light-does
- Hold my shade | N | ambient/room-lamp.md#what-the-controller-light-does
- Glow through shows | N | ambient/room-lamp.md#what-the-controller-light-does
- Room Lamp = room lamp; Room lamp | N | ambient/room-lamp.md | The lamp lumap drives in the room
  between shows and from cues: the light on your game controller, or a lamp that another app
  switches.
- lamp = lamps | H | ambient/controller-lamps.md
- Ambient = Ambient Mode; Ambient scene; ambient scene; Ambient content | N |
  ambient/room-switch.md
- atmosphere = atmospheres | W | ambient/atmospheres.md
- piece = pieces | H | ambient/pieces.md
- Pieces on your wall = room canvas | N | ambient/pieces.md#the-room-canvas
- day part = day parts | W | ambient/day-parts.md
- golden hour | W | ambient/day-parts.md
- Follow real sun | N | ambient/day-parts.md#follow-the-real-sun
- presence = Presence | H | ambient/presence.md
- manual override = Manual override; Resume Auto | W | ambient/presence.md#the-manual-override
- Auto Between Shows = On Now | N | ambient/room-switch.md#the-switch
- between shows | H | ambient/room-switch.md
- automation = automations; Automations; IFTTT | W | ambient/automations.md
- IFTTT | N | ambient/automations.md
- blueprint = blueprints; Blueprints | W | ambient/automations.md#starting-from-a-blueprint
- trigger = triggers | H | ambient/automations.md#triggers
- cooldown = Cooldown | W | ambient/automations.md#the-card
- live trace = Live trace | W | ambient/automations.md#the-card
- topic = topics | H | ambient/automations.md#triggers | The name a message to lumap goes by
  (doorbell, alert), so that a rule can wait for that message only.
- notification = notifications; Notifications; wall notice | H | ambient/notifications.md
- Notifications banner | N | ambient/notifications.md#the-banner
- Notifications glow | N | ambient/notifications.md#the-glow
- Wall toast | N | ambient/automations.md#actions
- soundscape = soundscapes; Ambient sound; ambient sound | W | ambient/sound.md
- spatial sound = spatial JSON; Near to far | W | ambient/sound.md
- Keep the room running | N | ambient/after-a-restart.md
- watchdog = restart-on-stall | W | ambient/after-a-restart.md | A second, tiny copy of lumap that
  starts it again if it stops answering.
- Eco = Eco mode; Always Eco; Power mode; power saver | N | ambient/power.md
- Adapt to room light | N | ambient/pieces.md
- Check legibility | N | ambient/pieces.md
- Preview an hour | N | ambient/day-parts.md
- Re-fit = Redesign; Hand to lab | N | rig/alignment.md
- Backdrop = Piece backdrop | H | ambient/pieces.md#the-piece-inspector
- breath pacer = Breath pacer; Feel each breath | W | ambient/room-lamp.md#breathing-and-flashes

The rig
- projector = projectors | H | rig/projectors.md
- output = outputs; Output | H | reference/glossary.md#projector
- display = displays; Display | H | rig/projectors.md
- monitor = monitors | H | rig/projectors.md
- One projector per display | N | rig/projectors.md
- Stage view | N | rig/stage-view.md
- Identify | N | rig/projectors.md
- gamma = contrast; gain; Sharpness | W | rig/colour.md
- white balance = Reset white balance; Measure from white photo | W | rig/colour.md
- linear light = Mix in linear light | W | rig/colour.md
- edge blending = Edge blending; Blending; blending | W | rig/edge-blending.md
- blend gamma = Gamma match; gamma match | W | rig/edge-blending.md
- overlap = overlaps | H | rig/edge-blending.md
- test pattern = test patterns; Test pattern | W | rig/test-patterns.md
- Test Card | N | get-started/top-bar.md
- keystone | W | design/corner-pin.md
- camera = cameras | H | rig/camera.md
- Camera card | H | rig/camera.md
- lag | W | rig/several-cameras.md | How far the camera's picture runs behind what the projector
  shows. lumap measures it and waits that long before it takes a photo.
- exposure | W | rig/action-camera.md
- clipped = washed out; washes out | W | rig/scan-details.md
- glare = Glare | W | rig/calibration-studio.md | A shiny patch that throws the projector's light
  straight back, so it dazzles and the camera cannot read it.
- USB tether = tether | W | rig/action-camera.md
- action camera = Action camera | W | rig/action-camera.md
- phone camera = Phone Link; virtual camera | W | rig/phone-camera.md | A phone that Windows or an
  app shows to the computer as if it were a webcam.
- second view = Second view | W | rig/several-cameras.md#what-each-camera-is-for
- Film only | N | rig/several-cameras.md#what-each-camera-is-for
- walkaround = Walk around the room; Use walkaround | W | rig/several-cameras.md#walkaround
- place by light = Place by light | W | rig/several-cameras.md#place-by-light
- audience seat = audience seats; Audience seat | W | rig/several-cameras.md#walkaround
- blind spot = blind spots | W | rig/several-cameras.md
- scan = scans; Scan; Scan the room; scanned; scanning | H | rig/scan.md
- stripes = striped | H | rig/scan-details.md
- careful scan = Scan carefully | W | rig/scan-daylight.md
- Quick Scan | N | rig/calibration-studio.md
- Calibration Studio = Room Calibration Studio | N | rig/calibration-studio.md
- calibration = calibrate; calibrated | W | rig/calibration-studio.md | Working out exactly where
  every dot of a projector's picture lands in the room. In lumap the scan does it.
- Pre-Flight Check = preflight; pre-flight | W | rig/calibration-studio.md
- close-up = close-ups; Scan closer; Sharpen unsure spots | W |
  rig/scan-details.md#how-the-scan-checks-itself
- relief = Relief | W | rig/scan.md#what-it-found | The shape of the wall: what stands out from it
  and what lies behind, as the scan measured it.
- reveal | H | rig/scan.md#what-it-found
- drift = projector drift; Check projector drift | W | rig/calibration-studio.md | A projector or
  the camera has moved a little since the scan, so the pictures no longer sit where they did.
- alignment check = Check alignment; Alignment check | W | rig/alignment.md
- Check position | N | rig/alignment.md
- Check glare | N | rig/calibration-studio.md
- room spot = room spots; Saved room spots; Room mappings; mapping | H | rig/room-spots.md
- controller = controllers; game controller | H | rig/controllers.md
- DualSense = DualShock 4; DualShock | N | rig/controllers.md
- DS4Windows | N | rig/controllers.md#setting-up-ds4windows | A free program by others that makes
  Windows see a PlayStation controller as an Xbox one. lumap no longer needs it.
- XInput | N | rig/controllers.md#where-controllers-come-from
- UDP | N | rig/controllers.md#setting-up-ds4windows
- Passthru | N | rig/controllers.md#setting-up-ds4windows
- light bar = lightbar; Light bar | W | rig/controllers.md | The strip of light on a PlayStation
  controller.
- Locate controller = Locate all lamps; locate the controller | N |
  rig/controllers.md#locate-controller
- haptic clip = haptic clips; Haptic clip studio | W | rig/sticks-and-rumble.md#haptic-clip-studio
  | A short pattern of vibration you draw yourself, like a tiny song for the controller's two
  motors.
- duty = keyframe | W | rig/sticks-and-rumble.md#haptic-clip-studio
- deadzone = Stick deadzone | W | rig/sticks-and-rumble.md#the-deadzone
- Centre sticks | N |
  rig/sticks-and-rumble.md#centre-sticks-a-worn-stick-that-never-comes-back-to-the-middle
- rumble = Vibration | W | rig/sticks-and-rumble.md

Surfaces and what they show
- surface = surfaces; Surface; Surfaces | H | design/surfaces.md
- warp = warps | W | design/surfaces.md
- corner pin = Corner pin; corner-pin | W | design/corner-pin.md
- Bezier mesh = Bezier; curved mesh | W | design/bezier-mesh.md | A net of points laid over the
  picture. Move a point and the picture bends with it, for a wall or object that is round.
- homography | W | design/corner-pin.md
- mask = masks; Masks | W | design/masks-and-pins.md
- cut-out = cut-outs; Cut-out | W | design/masks-and-pins.md
- window = windows; Window | H | design/masks-and-pins.md
- feather = Feather | W | design/masks-and-pins.md
- pin = pins; Pin a point; Pins | H | design/picking-surfaces.md
- Pick Surface = Magic Wand; Wand | N | design/picking-surfaces.md
- Find surfaces = Found surfaces | N | design/picking-surfaces.md
- Straight screen | N | design/whole-room.md#map-with-the-wall
- Fit to scan = Snap to edges; Make level; Square to the object | N |
  design/whole-room.md#map-with-the-wall
- Balance levels | N | design/picking-surfaces.md
- Wall photo = wall photo | N | design/whole-room.md#map-with-the-wall
- Edit on the wall | N | design/canvas.md
- crop = Crop | W | design/surfaces.md | Using only a part of a picture or film, as if you cut the
  rest off.
- blend mode = Brighten (add); Light (screen); Darken (multiply) | W | design/surfaces.md
- opacity = Opacity | H | design/surfaces.md
- layer = layers; Layers | H | design/align-lock-order.md
- Apply across the whole room = across the room | N | design/whole-room.md | Lays one picture over
  every surface in the room, each showing the part where it stands.
- Whole room | N | design/whole-room.md
- room view = Design on the room | W | design/design-on-the-room.md
- focus map = Focus map | W | design/focus-map.md
- Simulate room optics | N | design/focus-map.md#focus-optics-and-room-features
- room features = Room features; scanned feature | W | design/room-effects.md | The ledges,
  corners and cluttered places the scan found, which effects and pieces can use.
- ledge = ledges; lip; lips | W | design/room-effects.md
- depth step = depth steps; depth edge; depth edges | W | design/room-effects.md
- keep-dark clutter = clutter; Respect keep-dark clutter | W | design/room-effects.md
- unreached shadow = unreached shadows; Unreached shadows; Unreached | W | design/focus-map.md
- Library | N | design/library.md
- content = Content | H | reference/glossary.md#content-1
- source = sources; Source | H | reference/glossary.md#content-1
- media | H | design/media.md
- look = looks; Looks | H | design/looks.md
- generator = generators; Generator | W | reference/glossary.md#generator
- style pack = style packs; Style pack | W | design/style-packs.md
- widget = widgets; Widgets | W | design/widgets.md
- Now playing = now playing | N | design/status-and-now-playing.md
- Device status = device status | N | design/status-and-now-playing.md
- Status tiles = status tiles | N | design/room-widgets.md
- VU meter = VU meters; VU | N | design/room-widgets.md
- clock face = clock faces | W | design/clocks.md
- Mote = Mote Pet | N | design/creatures-and-illusions.md#mote-the-pet
- creature = creatures; Creatures & 3D; Wall Residents; pet | W |
  design/creatures-and-illusions.md
- 3D illusion = 3D illusions; 3D Illusion; illusion; illusions | W |
  design/creatures-and-illusions.md#3d-illusions
- waypoint = waypoints | W | design/creatures-and-illusions.md#mote-the-pet | A point on the path
  Mote walks. Drag it to move the path.
- room effect = room effects; Room FX; Room effects | W | design/room-effects.md
- camera feed = Live camera; Layered camera | H | design/camera-as-content.md
- Spout = Spout sender; Spout receiver | N | design/media.md | A Windows way for one program to
  hand its live picture to another, with no file in between. lumap can show what a game or
  TouchDesigner draws.
- Syphon | N | reference/requirements.md#not-supported-yet
- strobe = flicker | W | design/media.md | Light that flashes fast. It can cause a seizure in some
  people: ask the room first.
- LRC = .lrc | N | design/room-widgets.md

The app's window
- workspace = workspaces; Workspaces | W | get-started/window.md#the-workspaces
- Rig | N | get-started/window.md#rig
- Design | H | get-started/window.md#design
- Interactive | H | get-started/window.md#interactive
- Perform | H | perform/console.md
- Starter = Studio | H | get-started/window.md#starter-and-studio
- Wall Sim | N | get-started/wall-sim.md
- Hold Wall = HELD | N | get-started/top-bar.md#hold-wall
- Push to Wall = Push to Wall (Fade); Push to wall | N | get-started/top-bar.md#hold-wall
- Resume Live = Resume live | N | get-started/top-bar.md#hold-wall
- output pill | W | get-started/top-bar.md
- command palette = Command palette | W | get-started/top-bar.md#command-palette
- coach bar = Show coach bar | W | get-started/top-bar.md
- inspector = inspectors | W | get-started/window.md#design | The panel on the right with the
  settings of whatever you clicked.
- canvas = Canvas | H | design/canvas.md
- overlay = overlays; Overlays | W | design/canvas.md | Something lumap draws over the canvas to
  help you (the grid, the focus map, the shadows). The projectors do not show it.
- autosave = autosaves | W | get-started/files.md
- ffmpeg = ffplay; ffprobe | N | get-started/files.md#where-ffmpeg-comes-from | A free program
  that reads films and music for lumap. The installer brings it, so there is nothing to do.
- TOML = .lumap.toml | N | reference/project-file.md
- schema_version = schema version | W | reference/project-file.md
- magenta and black | W | reference/troubleshooting.md#a-surface-is-magenta-and-black
- GPU = graphics card | N | reference/requirements.md#graphics | The part of the computer that
  draws pictures: the graphics card.
- DirectX = DX12; Vulkan | N | reference/requirements.md#graphics

Games and people
- Game Mode | N | interactive/game-mode.md
- Room Breaker | N | interactive/room-games.md#room-breaker
- Light Chase | N | interactive/room-games.md#light-chase
- Echo the Room | N | interactive/room-games.md#echo-the-room
- Cool Wall | N | interactive/room-games.md#cool-wall
- Paint the Room | N | interactive/room-games.md#paint-the-room
- Beat Catch | N | interactive/room-games.md#beat-catch
- Mote Fetch | N | interactive/room-games.md#mote-fetch
- player seat = seat; seats | H | interactive/players.md#seats-and-colours
- AI Companion = Companion | N | interactive/companion.md | A face on your wall that an AI of your
  own (Claude, say) can move, speak through and show messages with. It looks for places where it
  can be read.
- dead zone = dead zones | W | interactive/companion.md | A place you tell the AI Companion to
  stay out of.
- SafeMap | N | interactive/companion.md
- wake word = Wake word | W | interactive/companion.md | The word that makes the companion listen,
  so that it ignores everything else it hears.
- TTS = OS TTS | N | interactive/companion.md
- speech-to-text | W | interactive/companion.md
- Companion SDK = SDK | N | developers/companion-clients.md
- API key = Anthropic API; API | N | interactive/co-pilot.md
- Co-Pilot = Lumap Co-Pilot | N | interactive/co-pilot.md
- Claude | N | interactive/co-pilot.md | The AI made by Anthropic that answers as the Co-Pilot.
- Auto-approve read-only Co-Pilot steps | N | interactive/co-pilot.md
- zone = zones | H | interactive/zones-and-gestures.md
- gesture = gestures | W | interactive/zones-and-gestures.md
- Camera learn = Camera Learn | N | interactive/zones-and-gestures.md
- hand model = hand models; MediaPipe | W | interactive/hands.md | The file that teaches lumap
  what a hand looks like. It runs on your computer and sends nothing out.
- pinch | H | interactive/hands.md
- Audience view | N | interactive/audience-view.md

Running the show
- cue = cues; Cues | W | perform/cues.md
- GO | N | perform/cues.md
- fade = fades | H | perform/cues.md
- follow-on = follow-ons | W | perform/self-running-list.md
- GO guard | N | perform/cues.md
- countdown = Countdown | W | perform/console.md#greyed-out-buttons-and-the-countdown
- safety bus = safety bar | W | perform/console.md | The bar in Perform with the buttons that must
  always work: GO, Back, Pause and Blackout.
- master = Master | H | reference/glossary.md#master
- blackout = Blackout; BLACKOUT | W | reference/glossary.md#blackout
- show mode = Show mode | W | perform/go-live.md
- Go live = go live | H | perform/go-live.md
- LIVE LOCK | N | perform/go-live.md#in-short
- setlist = setlists; Show playlist | W | perform/setlists.md
- Music tab = songs | H | perform/music.md
- crossfade = Crossfade | W | perform/music.md | One thing fades out while the next fades in.
- BPM = tempo; Tap BPM | N | perform/show-maker.md
- bar = bars | H | perform/show-maker.md
- show maker = Show maker; Make the show; made show | W | perform/show-maker.md
- hits | H | perform/show-maker.md
- Beat & energy | N | perform/show-maker.md
- recording = Record show | H | perform/recording.md
- take = takes | H | perform/beat-cut.md
- beat cut | W | perform/beat-cut.md
- sync flash = Sync flash | W | perform/recording.md
- OSC | N | perform/control.md#osc
- OSC feedback = Feedback | H | perform/control.md#osc
- OSC address = parameter address; address | H | reference/osc.md | The name of one control in
  lumap, such as /cue/go. Send a message to it and that control moves.
- port = ports; OSC port | H | perform/control.md#osc
- IP address = 127.0.0.1 | W | perform/control.md#osc
- MIDI | N | perform/control.md#midi-learn | The language of music keyboards and fader boxes.
  lumap can follow such a box's buttons and faders.
- MIDI learn = MIDI Learn | W | perform/control.md#midi-learn
- TouchOSC = Lemur | N | perform/control.md#osc
- QLab | N | perform/control.md#osc
- Bitfocus Companion = Stream Deck | N | perform/control.md#osc
- phone remote = Phone Remote; Phone remote | W | interactive/phone-remote.md
- PIN = Pairing PIN; PINs | N | interactive/phone-remote.md
- QR code = QR | N | interactive/phone-remote.md
- VPN = Tailscale | N | interactive/phone-remote.md
- firewall = Windows Firewall | W | interactive/phone-remote.md
- self-signed certificate = certificate | W | interactive/phone-remote.md | The proof a web page
  shows of who it is. lumap makes its own, so the phone warns once.

For developers
- Stage Kit = Game Mode Stage Kit; Complete Game Kit | N | developers/game-kit.md
- stage.json | N | developers/game-kit.md#stagejson-version-2
- surface role = surface roles; Surface roles | W | developers/game-kit.md
- baked warp = baked warps; Baked warps | W | developers/game-kit.md
- Vision OSC | N | reference/osc.md#what-lumap-sends-to-a-game | Messages lumap sends to your game
  about where people and hands are.
- the lab = lumap --lab; lab | H | developers/lab.md
- lab service | H | developers/lab.md
- MCP | N | developers/mcp.md
- HTTP = HTTPS | N | developers/lab.md
- JSON | N | developers/lab.md
- token | W | developers/lab.md | A long secret word that a program sends to prove that it may
  ask.
- webhook = webhooks | W | ambient/automations.md
- Unity = Unreal; Godot | N | developers/unity.md | A program for making games (Unreal and Godot
  are others).
- URP = HDRP | N | developers/game-kit.md
- KlakSpout | N | developers/unity.md
- LLM | N | developers/companion.md
- WSL = Docker; Hyper-V | N | interactive/phone-remote.md
- Energy Saver = Windows Energy Saver | N | ambient/power.md | The Windows switch that saves the
  battery. lumap can save power whenever it is on.
- Tap BPM | N | perform/show-maker.md | Tap along with the music and lumap works out how fast it
  is.
- drone = Tanpura drone; tanpura | W | ambient/sound.md
- hex colour = RRGGBB | W | reference/osc.md#lightbar

Words to leave out (say it plainly instead)
- OKLab = k-means | N | ambient/notifications.md
- hysteresis = debounced | W | ambient/presence.md
- WMI = CIM; ACPI; sysctl | N | design/room-widgets.md
- CoreAudio = Windows Media Transport Controls | N | design/status-and-now-playing.md
- ONNX = OpenCV Zoo | N | interactive/hands.md
- DAW | N | design/room-widgets.md
- HUD | N | design/status-and-now-playing.md
- MPEG-4 = AAC | N | perform/recording.md
- SHA-256 = checksum | N | get-started/files.md#updates
- UV = RenderTexture | N | developers/game-kit.md

More names
- Pomodoro = Timer & Pomodoro | N | design/widgets.md | A way of working: 25 minutes of work, a
  short break, and again. The timer counts both.
- breathing pattern = 4-7-8; Box 4-4-4-4; Coherent 5.5-5.5 | N | design/widgets.md
- game difficulty = Game difficulty; Chill; Arcade | N | interactive/game-mode.md
- Full remote = Show operator; Room remote; Guest remote; Game pad | N |
  interactive/phone-remote.md
- Hold to talk = Push to talk | N | interactive/phone-remote.md
- Audio reactivity | N | design/room-effects.md | How strongly the effect moves with the music.
- viewpoint = Viewpoint | W | design/creatures-and-illusions.md#3d-illusions
- Edge trim = Tolerance | N | design/picking-surfaces.md | Tolerance: how different a colour may
  be and still count as the same object. Edge trim: how far the shape is pulled in from the
  object's edge.
- Screen stays on | N | interactive/phone-remote.md

Names of the things in the Library (each links to the line that shows it)
- Snow that settles | N | design/room-effects.md
- Tesla arcs | N | design/room-effects.md
- Shadow portals | N | design/room-effects.md
- Relief contours | N | design/room-effects.md
- Cascade and pool | N | design/room-effects.md
- Bioluminescent overgrowth | N | design/room-effects.md
- Room wave tank | N | design/room-effects.md
- Perching fireflies | N | design/room-effects.md
- Paint with light | N | design/room-effects.md
- Paint with your hand | N | interactive/hands.md
- Letters | H | design/room-effects.md
- Edges of the room | N | design/design-on-the-room.md
- 3D Globe = Recessed Box Hole; Floating 3D Sprite | N |
  design/creatures-and-illusions.md#3d-illusions
- Moon & sun = Moon and sun | N | design/room-widgets.md#moon-and-sun-message-board-and-weather
- Message board | N | design/room-widgets.md#moon-and-sun-message-board-and-weather
- Weather forecast | N | design/room-widgets.md#moon-and-sun-message-board-and-weather
- Photo frame = Quote of the day; To-do list; Habit grid; Day agenda | N | design/widgets.md
- Audio scope = Vinyl platter; Radial spectrum; Oscilloscope ribbon | N | design/room-widgets.md
- System HUD | N | design/room-widgets.md
- Kinetic lyrics | N | design/room-widgets.md
- Split flap = Sun horizon; Bauhaus clock; Word clock; Orbit clock; Pulse clock | N |
  design/clocks.md
- Retro LCD = Ink on paper; Horology; Synthwave | N | design/style-packs.md
- Gallery = Cinema; Organic; Neon; Minimal | H | design/style-packs.md
- Warm room = Desk focus; Calm night; Rainy day; Sunlit loft; Morning wind; Vinyl listening room;
  Breath and sanctuary; Studio telemetry; Fireside and seasons | N | ambient/atmospheres.md
- names of looks = Astrolabe vault; Kyoto rain window; Cathedral corridor; Kintsugi moon; Cove
  molding; Water caustics; Cartographer compass; Abyssal hallway; Orbital airlock; Escher
  stairwell; Bioluminescent jelly; Monolith rift; Floating Saturn; Nocturnal alley; Tesseract
  prism; Clockmaker workshop; Neon subway portal; Paper-cut forest; Ukiyo-e torii storm; Cathedral
  stained glass; Lantern attic village; Cafe wall; Barber pole; Infinite shaft; Spinning column;
  Stepping feet; Lilac chaser; Waterfall drift; Edge chase; Neon outline; Breathing bricks; Night
  windows; Wire cube; Topo contours; Bauhaus grid; Sun shafts; CRT phosphor; Kinetic moire; Rain
  on glass; Northern lights; Hearth embers; Solar nebula; Ink flow; Disco floor; Laser lissajous;
  Cherry blossoms; Sky lanterns; Frost crystal | N | design/looks.md#scenes-and-illusions | One
  picture each; the sentence is the look's own line in looks.rs, shown by the gallery page of
  docs-looks-gallery.
- one-word looks = Scanner; Tetris; Campfire; Starfield; Kaleido; Anniversary; Candlelight;
  Plasma; Radar | H | design/looks.md#scenes-and-illusions | As above.
