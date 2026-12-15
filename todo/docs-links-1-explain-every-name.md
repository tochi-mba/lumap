---
id: docs-links-1-explain-every-name
title: Keyword links 1 of 7: say what 68 names mean that the docs use or the app shows and no page explains, first Light Bridge
status: open
priority: 1
area: docs
files: [docs/ambient/room-lamp.md, docs/get-started/top-bar.md, docs/design/surfaces.md, docs/design/room-effects.md, docs/rig/colour.md, docs/rig/controllers.md, docs/perform/control.md, docs/reference/glossary.md, crates/lumap-core/src/light_bridge.rs]
depends: []
added: 2026-12-15
---
The owner's wish (2026-12-15): as on Wikipedia, a reader who does not know a word, for example
"Light Bridge", clicks it and comes to the place that explains it; "literally all keywords; the
docs must be perfect". Found by reading every page of `docs/nav.json`, What's new and the landing
page, and every name on the app's screens.

What is wrong: a link needs somewhere to go. 68 names are explained nowhere. Light Bridge is the
worst: four docs pages and the landing page name it and none says what it is, and the page about
the room lamp does not mention the Controller Lamp tiles at all.

What to do:
1. `docs/ambient/room-lamp.md` gets a section **What the controller light does**, with the four
   tiles of the Room Lamp panel's Controller Lamp in a table (Follow Show, Ambient Glow, Light
   Bridge, Lamp Off), the two ticks (Hold my shade, Glow through shows) and Solar Sun, and a
   section of its own:

       ## Light Bridge

       While no show runs, light leaves your wall, slides into your game controller, and comes
       back out onto the wall. An orb crosses the wall to where the controller lies, the
       controller's own light takes over and slowly changes colour, and then it bursts back
       out. One round takes about 12 seconds. It makes the room and the thing in your hand feel
       like one piece.

       You need a controller with a light (a PlayStation 5 or PlayStation 4 one), a scan, and
       the controller lying where a projector shines.

       1. Put the controller down where the projector's light falls on it.
       2. In Ambient, open **Room Lamp** and choose **Light Bridge**.
       3. Press **Locate controller**. The camera finds the controller by its light.

       Until it is found, the controller glows one steady shade. Move it, and you locate it
       again. With several controllers as lamps, all of them go in step.

   Read `crates/lumap-core/src/light_bridge.rs` and
   `crates/lumap-app/src/editor/panels/steps/lamp_ui.rs` once more before you publish it: the
   text above is from the code, not from a run.
2. `docs/get-started/top-bar.md` gets `## Hold Wall` (change things in private, then Push to Wall
   or Resume Live).
3. Every other name below gets its sentence where the list says, in that page's own flow (the
   first place the page needs the word), not in a heap at the end. The sentences are ready; mend
   them to fit, keep them plain (`docs/STYLE.md`, "Who we write for").
4. Words no reader needs are taken out and said plainly:
- **OKLab, k-means** (docs/ambient/notifications.md): Ways of working with colours inside lumap.
  Say "a colour that goes with the picture".
- **hysteresis, debounced** (docs/ambient/presence.md): Say "lumap waits a moment before it
  believes a change".
- **WMI, CIM, ACPI, sysctl** (docs/design/room-widgets.md): Places a program reads the computer's
  temperatures and loads from. Say "what Windows tells lumap".
- **CoreAudio, Windows Media Transport Controls** (docs/design/status-and-now-playing.md): Say
  "what Windows says is playing".
- **ONNX, OpenCV Zoo** (docs/interactive/hands.md): A file format and a public library of such
  files. Say "the hand model file".
- **DAW** (docs/design/room-widgets.md): A program for making music. Say it in full.
- **HUD** (docs/design/status-and-now-playing.md): Say "panel".
- **MPEG-4, AAC** (docs/perform/recording.md): The kinds of film and sound inside the video file.
  Say "a video file every phone and computer plays".
- **SHA-256, checksum** (docs/get-started/files.md#updates): Say "lumap checks that the download
  is complete and is ours".
- **UV, RenderTexture** (docs/developers/game-kit.md): Unity's own words (where a dot of a picture
  sits; a picture a camera draws into). Developers know them; link Unity's manual.

5. Every name below also gets an entry in `docs/reference/glossary.md`, one or two sentences and
   "See" the page.

The sentences:

`docs/ambient/room-lamp.md#light-bridge`
- **Light Bridge**: A glow that leaves the wall, slides into your game controller, and comes back
  out: an orb crosses the wall to the controller, the controller's own light takes over and
  changes colour, and the orb bursts back onto the wall. It plays while no show runs, and needs a
  controller with a light (DualSense, DualShock 4) that the camera has located in a projector's
  light; until then the controller glows one steady shade.

`docs/ambient/room-lamp.md#what-the-controller-light-does`
- **Follow Show**: The controller's light takes the colour of the show: what the cues, OSC or the
  shade chips give it.
- **Ambient Glow**: The controller glows one calm shade while no show runs; a show's cues still
  take it over.
- **Lamp Off**: The controller's light stays dark, except for a flash from a game or a
  notification.
- **Controller Lamp**: The part of the Room Lamp panel that says what the light on your game
  controller does: Follow Show, Ambient Glow, Light Bridge or Lamp Off.
- **Solar Sun** (also Fixed shade): Ambient Glow's colour walks through the day with the sun, from
  dawn to night, instead of keeping one fixed shade.
- **Hold my shade**: Keeps the shade you picked between shows instead of going over to the ambient
  glow; a show's cues still change it.
- **Glow through shows**: Keeps the calm glow (or the Light Bridge) going while a show runs,
  instead of giving the light to the cues.

`docs/ambient/automations.md`
- **IFTTT**: Short for "if this, then that": a rule that does something by itself when something
  else happens. Say "automation" and drop the letters.
- **webhook** (also webhooks): A web address that another service calls when something happens, so
  that lumap hears of it.

`docs/ambient/automations.md#actions`
- **Wall toast**: A short message that shows on the wall for a few seconds and goes.

`docs/ambient/sound.md`
- **spatial sound** (also spatial JSON, Near to far): A sound that comes from one place on the
  wall: quieter and duller the farther that place is from you.
- **drone** (also Tanpura drone, tanpura): One long, steady note under everything else; a tanpura
  is an Indian instrument that plays it.

`docs/ambient/pieces.md`
- **Adapt to room light**: Makes the pieces bolder in a bright room, and softer and warmer after
  dark.
- **Check legibility**: Looks for pieces that spill past their surface, words too small or too
  blurred to read, and light smeared over a ledge.

`docs/ambient/day-parts.md`
- **Preview an hour**: Shows how the ambient scene would look at another hour of the day, without
  waiting for it.

`docs/rig/alignment.md`
- **Re-fit** (also Redesign, Hand to lab): The choices when lumap sees that a projector has moved:
  Re-fit shifts the ambient pieces by as much as it moved, Redesign offers new places for pieces
  that fell off the wall's faces, Hand to lab copies a note for a script, Ignore leaves
  everything.

`docs/rig/colour.md`
- **gamma** (also contrast, gain, Sharpness): Gamma: how fast a picture goes from dark to bright
  in between; raise or lower it until the middle greys match the projector beside it. (Contrast:
  how far dark and bright are apart. Gain: how strong the red, green or blue light is.)
- **white balance** (also Reset white balance, Measure from white photo): Making white look the
  same on every projector, by turning its red, green and blue up or down.

`docs/get-started/top-bar.md`
- **Test Card**: Puts an alignment grid on every projector at once; choose it again to take it
  away.

`docs/design/corner-pin.md`
- **keystone**: The slanted shape a picture gets when the projector does not face the wall
  straight on. A corner pin puts it right.
- **homography**: The sum that turns a flat picture into how it looks from the side. Leave the
  word out of user pages.

`docs/rig/action-camera.md`
- **exposure**: How bright the camera takes its picture. Lower it when the lit wall comes out as
  plain white.
- **USB tether** (also tether): A phone sharing its internet connection with the computer through
  a cable.

`docs/rig/scan-details.md`
- **clipped** (also washed out, washes out): So bright in the photo that it is plain white, with
  nothing left to read.

`docs/rig/several-cameras.md`
- **blind spot** (also blind spots): A part of the wall the camera cannot see, because something
  stands in front of it.

`docs/rig/scan.md#what-it-found`
- **reveal**: The sweep of light after a scan that draws the edges and surfaces lumap found onto
  the real wall, so you can see whether they sit right.

`docs/rig/controllers.md`
- **DualSense** (also DualShock 4, DualShock): The PlayStation 5 controller (the PlayStation 4 one
  is the DualShock 4). Both have a light and motion sensors that lumap can use.

`docs/rig/controllers.md#where-controllers-come-from`
- **XInput**: The way Windows talks to Xbox controllers. It knows up to four, and passes on no
  light and no motion.

`docs/rig/controllers.md#setting-up-ds4windows`
- **UDP**: A quick way for programs to send each other small messages over a network; here, how
  DS4Windows passes on what the controller does.
- **Passthru**: The DS4Windows setting that stops it from changing the controller's light itself,
  so the colour lumap asks for stays.

`docs/rig/sticks-and-rumble.md#haptic-clip-studio`
- **duty** (also keyframe): Keyframe: a point on the curve where you set how strong the vibration
  is at that moment; lumap fills in between. Duty: how much of each pulse is on rather than off.

`docs/design/surfaces.md`
- **blend mode** (also Brighten (add), Light (screen), Darken (multiply)): How a surface mixes
  with what lies under it. Normal covers it; Brighten adds its light; Light does the same more
  gently and never burns out; Darken only takes light away.

`docs/design/room-effects.md`
- **ledge** (also ledges, lip, lips): The top edge of something that stands out from the wall,
  such as a shelf or a door frame. Snow settles on it, and Mote walks along it.
- **depth step** (also depth steps, depth edge, depth edges): A place where the wall suddenly goes
  back or comes forward, such as the side of a cupboard.
- **keep-dark clutter** (also clutter, Respect keep-dark clutter): A busy place (a full shelf, a
  pile of things) that looks bad with light on it, so lumap keeps its effects off it.

`docs/design/focus-map.md`
- **unreached shadow** (also unreached shadows, Unreached shadows, Unreached): A part of the wall
  the projector cannot light, because something stands in the way.

`docs/design/room-widgets.md`
- **VU meter** (also VU meters, VU): A pair of bars that jump with how loud the sound is.
- **LRC** (also .lrc): A small text file with the words of a song and the time of each line.

`docs/reference/requirements.md#not-supported-yet`
- **Syphon**: The Mac's counterpart of Spout. lumap does not have it yet.

`docs/get-started/top-bar.md#hold-wall`
- **Hold Wall** (also HELD): Freezes what the projectors show while you change things on the
  canvas, so nobody sees you work.
- **Push to Wall** (also Push to Wall (Fade), Push to wall): Fades the changes you made while the
  wall was held onto the projectors.
- **Resume Live** (also Resume live): Ends Hold Wall: from now on every change shows on the wall
  at once.

`docs/reference/project-file.md`
- **TOML** (also .lumap.toml): A plain way to write settings in a text file, one to a line, that a
  person can read.
- **schema_version** (also schema version): The number in a show file that says which version of
  lumap's file format it is in. lumap brings an older one up to date by itself.

`docs/reference/requirements.md#graphics`
- **DirectX** (also DX12, Vulkan): The parts of Windows (DirectX) and Linux (Vulkan) through which
  programs use the graphics card. Nothing to install.

`docs/interactive/companion.md`
- **TTS** (also OS TTS): Text to speech: the computer reads words out loud.
- **speech-to-text**: A program that writes down what you say.

`docs/developers/companion-clients.md`
- **Companion SDK** (also SDK): A folder of ready-made code and examples for a programmer who
  wants to connect something to lumap.

`docs/interactive/co-pilot.md`
- **API key** (also Anthropic API, API): API: the door through which one program asks another to
  do something. An API key is the password for such a door; an AI company charges what is used
  under it.

`docs/perform/show-maker.md`
- **BPM** (also tempo, Tap BPM): Beats per minute: how fast the music is.
- **bar** (also bars): A group of beats, four in most songs; the place where you would start
  counting one again. (Looks change on it.)

`docs/perform/recording.md`
- **sync flash** (also Sync flash): Half a second of light at the start of a take, by which lumap
  lines up the films of several cameras.

`docs/perform/control.md#osc`
- **port** (also ports, OSC port): A numbered door of the computer. A program that sends to lumap
  must use the number lumap listens on.
- **IP address** (also 127.0.0.1): The number by which a computer is found on your network.
  127.0.0.1 always means this computer itself.
- **TouchOSC** (also Lemur): An app for a tablet or phone (Lemur is another) on which you build
  your own page of buttons and faders.
- **QLab**: A Mac program that theatres use to run sound, light and film from one list.
- **Bitfocus Companion** (also Stream Deck): A program for boxes of little buttons with pictures
  on them; not the same thing as lumap's AI Companion.

`docs/interactive/phone-remote.md`
- **VPN** (also Tailscale): A private tunnel over the internet. While one is on, a phone on your
  Wi-Fi may not reach the computer.
- **firewall** (also Windows Firewall): The part of Windows that decides which devices may reach a
  program. It asks once: allow lumap on private networks.
- **WSL** (also Docker, Hyper-V): Windows tools for programmers that add network addresses a phone
  cannot use; lumap leaves those out.

`docs/developers/lab.md`
- **HTTP** (also HTTPS): The way a web browser asks for a page. A program can use it to ask lumap
  for something.
- **JSON**: A plain-text way for programs to write down a list of things and their values.

`docs/developers/game-kit.md`
- **URP** (also HDRP): The two newer ways Unity draws a scene. You chose one when you made the
  project.

`docs/developers/unity.md`
- **KlakSpout**: A free add-on that lets a Unity game send its picture over Spout.

`docs/developers/companion.md`
- **LLM**: An AI that reads and writes text, such as Claude.

`docs/reference/osc.md#lightbar`
- **hex colour** (also RRGGBB): A colour written as six letters and numbers (red, green, blue),
  such as #F5A524 for amber.

`docs/design/widgets.md`
- **breathing pattern** (also 4-7-8, Box 4-4-4-4, Coherent 5.5-5.5): The numbers are seconds:
  breathe in, hold, breathe out (and hold again). 4-7-8 is in for 4, hold for 7, out for 8.

Answers to what may come up:
- A name that only the app shows (Adapt to room light, Re-fit, Test Card) still gets its
  sentence: the app's help will lead to it.
- "bar" means a bar of music and a strip on the screen; "stage" means Stage view and a game's
  stage; "Arcade" was the launcher and is a difficulty. Say which, each time.
- "deadzone" is the stick's, "dead zone" is the companion's keep-out place: keep the app's
  spelling, and let each glossary entry point at the other.
- A page that goes over 1200 words is split or cut, as STYLE says.

Done when: a script search finds each name with its sentence on its page; `cargo xtask check-docs`
and `check-site-docs` pass (the pages rebuilt with `cargo xtask docs`); the developers' words stay
on the developers' pages.
