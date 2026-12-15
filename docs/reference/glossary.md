---
updated: 2026-12-15
related: [../get-started/window.md]
---
# Glossary

What each word in the app and in these docs means.

Every word that lumap or these pages use in a way of their own, one meaning each. "Also" gives the
other names for the same thing, in the app or in a show file. Each entry says where to read more.

## The app's window

### workspace

One of the five parts of the editor, switched in the top bar or with 1 to 5: Rig, Design, Ambient, Interactive and Perform.

More about it: [The window](../get-started/window.md#the-workspaces).

### Rig

The workspace for projectors and the camera: placing projectors, scanning the room, blending and calibration.

More about it: [The window](../get-started/window.md#rig).

### Design

The workspace for surfaces and what they show: the Surfaces list, the Library and the settings of the surface you picked.

More about it: [The window](../get-started/window.md#design).

### Ambient

The workspace for what the room shows between shows: the ambient scene, automations and the room lamp.

Also: Ambient Mode.

More about it: [The ambient scene](../ambient/room-switch.md).

### Interactive

The workspace for games, creatures and the AI Companion: the things that answer people.

More about it: [The window](../get-started/window.md#interactive).

### Perform

The workspace you run the show from: cues, GO, music and the controllers. It stays on screen, locked, in show mode.

More about it: [The Perform console](../perform/console.md).

### Starter and Studio

The two ways the window can look. Starter keeps the advanced sections folded, Studio opens them by itself; neither hides anything.

Also: Starter, Studio.

More about it: [The window](../get-started/window.md#starter-and-studio).

### Stage view

A view of the canvas that shows every projector where it sits beside the others.

More about it: [Stage view](../rig/stage-view.md).

### Wall Sim

A small window that shows the show on the photo of your scanned room, so you can rehearse with no projector plugged in.

Also: Simulated Wall.

More about it: [Wall Sim](../get-started/wall-sim.md).

### Hold Wall

Freezes what the projectors show while you change things on the canvas, so nobody sees you work.

More about it: [The top bar and the command palette](../get-started/top-bar.md#hold-wall).

### Push to Wall

Puts the changes you made while the wall was held onto the projectors. The wall stays held for the next change.

Also: Push to Wall (Fade).

More about it: [The top bar and the command palette](../get-started/top-bar.md#hold-wall).

### Resume Live

Ends Hold Wall: from now on every change shows on the wall at once.

More about it: [The top bar and the command palette](../get-started/top-bar.md#hold-wall).

### Test Card

Puts an alignment grid on every projector at once. Choose it again to take it away.

More about it: [The top bar and the command palette](../get-started/top-bar.md#test-card).

### output pill

The button in the top bar that says what the projectors are doing: off, live, held or black. Click it to send the show to a display.

More about it: [The top bar and the command palette](../get-started/top-bar.md).

### command palette

A search box for everything in lumap, opened with Ctrl+K. Type part of a name and press Enter.

More about it: [The top bar and the command palette](../get-started/top-bar.md#command-palette).

### coach bar

The line under the top bar that says what to do next, with one button that does it.

More about it: [The top bar and the command palette](../get-started/top-bar.md).

### inspector

The panel on the right with the settings of whatever you clicked.

More about it: [The window](../get-started/window.md#design).

### canvas

The big picture in the middle of the window, where you drag surfaces into place.

More about it: [The canvas](../design/canvas.md).

### overlay

Something lumap draws over the canvas to help you, such as the grid, the focus map or the shadows. The projectors do not show it.

More about it: [The canvas](../design/canvas.md).

### autosave

lumap saving your show by itself every so often, so a crash or a power cut loses little.

More about it: [Files, settings and updates](../get-started/files.md).

### ffmpeg

A free program that reads films and music for lumap. The installer brings it, so there is nothing to do.

Also: ffplay, ffprobe.

More about it: [Files, settings and updates](../get-started/files.md#where-ffmpeg-comes-from).

### .lumap.toml

The show file: one plain-text file that holds projectors, surfaces, content, cues and settings.

More about it: [Files, settings and updates](../get-started/files.md#show-files).

### TOML

A plain way to write settings in a text file, one to a line, that a person can read. Show files are written in it.

More about it: [The project file](project-file.md).

### schema_version

The number in a show file that says which version of lumap's file format it is in. lumap brings an older one up to date by itself.

Also: schema version.

More about it: [The project file](project-file.md).

### magenta and black

The checks a surface shows when lumap cannot find or read its content, so a missing file is easy to spot.

More about it: [Troubleshooting](troubleshooting.md#a-surface-is-magenta-and-black).

### GPU

The part of the computer that draws pictures: the graphics card.

Also: graphics card.

More about it: [System requirements](requirements.md#graphics).

### DirectX

The parts of Windows (DirectX) and Linux (Vulkan) through which programs use the graphics card. There is nothing to install.

Also: DX12, Vulkan.

More about it: [System requirements](requirements.md#graphics).

## The rig

### projector

One window of lumap that fills one projector. Set up in Rig.

More about it: [Projectors and displays](../rig/projectors.md).

### output

Another word for a projector, used in OSC addresses and in the show file.

More about it: [projector](#projector).

### display

A screen or projector as the computer sees it (Display 1, Display 2). A projector in lumap is placed on a display.

Also: monitor.

More about it: [Projectors and displays](../rig/projectors.md).

### One projector per display

A button that makes one projector in lumap for every display the computer has, each placed and full size.

More about it: [Projectors and displays](../rig/projectors.md).

### Identify

Shows each projector's name and number on its own picture for three seconds, so you know which is which.

More about it: [Projectors and displays](../rig/projectors.md).

### gamma

How fast a picture goes from dark to bright in between. Change it until the middle greys match the projector beside it.

More about it: [Projector colour](../rig/colour.md).

### contrast

How far apart the dark and the bright parts of a picture are.

More about it: [Projector colour](../rig/colour.md).

### gain

How strong one colour of a projector's light is: red, green or blue.

More about it: [Projector colour](../rig/colour.md).

### white balance

Making white look the same on every projector, by turning its red, green and blue up or down.

More about it: [Projector colour](../rig/colour.md).

### linear light

Adding brightness the way real light adds up on a wall, so crossfades stay even and soft edges keep their colour.

More about it: [Projector colour](../rig/colour.md).

### overlap

The strip of wall that two projectors both light. Edge blending hides it.

More about it: [Edge blending](../rig/edge-blending.md).

### test pattern

A still picture for lining projectors up: a grid, a crosshair, colour bars, grey steps. It never shows in show mode.

More about it: [Test patterns](../rig/test-patterns.md).

### keystone

The slanted shape a picture gets when the projector does not face the wall straight on. A corner pin puts it right.

More about it: [Corner pin](../design/corner-pin.md).

### controller

A game controller. lumap can play games with it, light it as a lamp, or let its buttons run the show.

Also: game controller.

More about it: [Controllers](../rig/controllers.md).

### DualSense

The PlayStation 5 controller; the PlayStation 4 one is the DualShock 4. Both have a light and motion sensors that lumap can use.

Also: DualShock 4, DualShock.

More about it: [Controllers](../rig/controllers.md#where-controllers-come-from).

### DS4Windows

A free program by others that makes Windows see a PlayStation controller as an Xbox one. lumap works with it and without it.

More about it: [Controllers](../rig/controllers.md#setting-up-ds4windows).

### XInput

The way Windows talks to Xbox controllers. It knows up to four, and passes on no light and no motion.

More about it: [Controllers](../rig/controllers.md#where-controllers-come-from).

### UDP

A quick way for programs to send each other small messages. DS4Windows uses it to pass on what the controller does.

More about it: [Controllers](../rig/controllers.md#where-controllers-come-from).

### Passthru

The DS4Windows setting that stops it from changing the controller's light itself, so the colour lumap asks for stays.

More about it: [Controllers](../rig/controllers.md#setting-up-ds4windows).

### light bar

The light on a PlayStation controller.

Also: lightbar.

More about it: [Controllers](../rig/controllers.md).

### Locate controller

Finds a PlayStation controller in the room: its light turns white for about a second while the camera watches.

Also: Locate all lamps, Locate the lamp.

More about it: [Controllers](../rig/controllers.md#locate-controller).

### haptic clip

A short pattern of vibration you draw yourself, like a tiny song for the controller's two motors.

More about it: [Sticks and rumble](../rig/sticks-and-rumble.md#haptic-clip-studio).

### keyframe

A point on a curve where you say how strong something is at that moment. lumap fills in between.

More about it: [Sticks and rumble](../rig/sticks-and-rumble.md#haptic-clip-studio).

### duty

How much of each pulse of a rumble is on rather than off.

More about it: [Sticks and rumble](../rig/sticks-and-rumble.md#haptic-clip-studio).

### deadzone

How far a controller's stick must move before lumap listens to it. (The place an AI Companion keeps out of is a dead zone.)

More about it: [Sticks and rumble](../rig/sticks-and-rumble.md#the-deadzone).

### Centre sticks

Teaches lumap where a worn stick rests, so the controller no longer steers by itself.

More about it: [Sticks and rumble](../rig/sticks-and-rumble.md#centre-sticks-a-worn-stick-that-never-comes-back-to-the-middle).

### rumble

The controller shaking in your hand.

More about it: [Sticks and rumble](../rig/sticks-and-rumble.md).

## Surfaces and masks

### surface

One shape on a projector that shows content. You drag its corners, or its points, onto the real wall.

More about it: [Surfaces](../design/surfaces.md).

### warp

How a surface bends its content to fit the wall: a corner pin or a Bezier mesh.

More about it: [Surfaces](../design/surfaces.md).

### corner pin

A warp with four corners: drag each one onto the real wall. A rectangle on a slanted wall then still looks like a rectangle from the front.

Also: corner-pin.

More about it: [Corner pin](../design/corner-pin.md).

### Bezier mesh

A net of points laid over the picture. Move a point and the picture bends with it, for a wall or object that is round.

Also: curved mesh.

More about it: [Curved surfaces](../design/bezier-mesh.md).

### mask

A shape on a surface that hides part of it. Every mask is a cut-out or a window.

More about it: [Masks and pins](../design/masks-and-pins.md).

### cut-out

A mask that hides what is inside it, for a door or a picture frame on the wall.

More about it: [Masks and pins](../design/masks-and-pins.md).

### window

A mask that shows only what is inside it. (A window of the computer is called a projector window in these pages.)

More about it: [Masks and pins](../design/masks-and-pins.md).

### feather

How soft the edge of a mask is, in percent. 0 is a hard edge.

More about it: [Masks and pins](../design/masks-and-pins.md).

### pin

A named spot of the real wall, such as a light switch, marked on a surface so that content can be aimed at it. (The number a phone asks for is the PIN.)

Also: Pin a point.

More about it: [Pick surfaces from the scan](../design/picking-surfaces.md).

### Pick Surface

Click an object in the photo of your wall and lumap outlines it for you.

Also: Magic Wand.

More about it: [Pick surfaces from the scan](../design/picking-surfaces.md).

### Find surfaces

Shows the flat areas the scan found in the room, ready to become surfaces with a click.

Also: Found surfaces.

More about it: [Pick surfaces from the scan](../design/picking-surfaces.md).

### Tolerance

How different a colour may be and still count as the same object, when you pick a surface from the photo.

More about it: [Pick surfaces from the scan](../design/picking-surfaces.md).

### Edge trim

How far a picked shape is pulled in from the object's edge, or pushed out past it.

More about it: [Pick surfaces from the scan](../design/picking-surfaces.md).

### Straight screen

Adds the biggest screen that looks upright and square from where the camera stood, however the projector leans.

More about it: [The whole room](../design/whole-room.md#map-with-the-wall).

### Fit to scan

Puts a surface in place from the scan: pulls its sides onto real edges, makes it level, or squares it to the object it lies on.

Also: Snap to edges, Make level, Square to the object.

More about it: [The whole room](../design/whole-room.md#map-with-the-wall).

### Balance levels

Brings pale surfaces down so they do not glare beside dark ones.

More about it: [Pick surfaces from the scan](../design/picking-surfaces.md).

### Wall photo

Draws the photo of your wall, as the projector sees it, over the canvas, so you can drag corners onto real edges.

More about it: [The whole room](../design/whole-room.md#map-with-the-wall).

### Edit on the wall

Draws the corners you drag on the real wall too, so you can look at the wall while you work.

More about it: [The canvas](../design/canvas.md).

### crop

Using only a part of a picture or film, as if you cut the rest off.

More about it: [Surfaces](../design/surfaces.md).

### blend mode

How a surface mixes with what lies under it: it covers it, adds its light to it, or only takes light away.

Also: Brighten (add), Light (screen), Darken (multiply).

More about it: [Surfaces](../design/surfaces.md#blend-modes).

### opacity

How solid a surface is: at 100 % it covers what is under it, at 0 % you do not see it.

More about it: [Surfaces](../design/surfaces.md).

### layer

The place of a surface in the pile. The one on top covers those under it.

More about it: [Align, lock and order](../design/align-lock-order.md).

### across the whole room

One picture laid over every surface in the room, each showing the part where it stands.

More about it: [The whole room](../design/whole-room.md).

## Content

### content

What a surface shows: a look, a picture, a film, a widget, the camera, a game.

More about it: [Images, video and other content](../design/media.md).

### source

Another word for content, used in OSC addresses and in the show file.

More about it: [content](#content-1).

### media

Your own files: pictures, films, GIFs and folders of frames.

More about it: [Images, video and other content](../design/media.md).

### Library

Design's tab of everything you can put on a surface. Click a tile to put it on the surface you picked.

More about it: [The content library](../design/library.md).

### look

A ready-made moving picture that needs no files, chosen from the Library.

More about it: [Looks](../design/looks.md).

### generator

The kind of content a look is made from: a pattern lumap draws itself, with a speed and a tint.

More about it: [Images, video and other content](../design/media.md).

### widget

Live information drawn on the wall: a clock, the weather, an agenda, the computer's status.

More about it: [Widgets](../design/widgets.md).

### room effect

Content that follows the real shape of your room, such as snow that settles on the shelves the scan found.

Also: Room FX.

More about it: [Room effects](../design/room-effects.md).

### style pack

A set of colours that clocks, widgets and notifications take together, so they look as if they belong to each other.

More about it: [Style packs](../design/style-packs.md).

### clock face

One of eight ways a clock can look, from plain hands to words that spell the time.

More about it: [Clocks](../design/clocks.md).

### Now playing

A panel with the song the computer is playing: its title, its cover and how far it is.

More about it: [Device status and now playing](../design/status-and-now-playing.md).

### Device status

A panel with the laptop's battery, the Wi-Fi and the phone's battery.

More about it: [Device status and now playing](../design/status-and-now-playing.md).

### Status tiles

Six small badges on the wall, such as "Door: Open", that another program can set.

More about it: [Room and studio widgets](../design/room-widgets.md).

### VU meter

A needle, or a bar, that jumps with how loud the sound is.

More about it: [Room and studio widgets](../design/room-widgets.md).

### LRC

A small text file with the words of a song and the time of each line.

Also: .lrc.

More about it: [Room and studio widgets](../design/room-widgets.md).

### breathing pattern

The numbers are seconds: breathe in, hold, breathe out. 4-7-8 is in for 4, hold for 7, out for 8.

Also: 4-7-8, Box 4-4-4-4, Coherent 5.5-5.5.

More about it: [Widgets](../design/widgets.md).

### Timer & Pomodoro

A way of working: 25 minutes of work, a short break, and again. The timer counts both.

Also: Pomodoro.

More about it: [Widgets](../design/widgets.md).

### Photo frame

A widget that fades through the photos of a folder.

More about it: [Widgets](../design/widgets.md).

### Quote of the day

A widget with one line of your own list, a new one every midnight.

More about it: [Widgets](../design/widgets.md).

### To-do list

A widget with up to eight things to do, typed or read from a text file.

More about it: [Widgets](../design/widgets.md).

### Habit grid

A widget with twelve weeks of dots, one for each day you kept a habit, and how many days in a row.

More about it: [Room and studio widgets](../design/room-widgets.md).

### Day agenda

A widget with today's events on a line, a needle at now, and what is next.

More about it: [Room and studio widgets](../design/room-widgets.md).

### Moon & sun

A widget with tonight's moon, and today's sunrise and sunset where you are.

More about it: [Room and studio widgets](../design/room-widgets.md#moon-and-sun-message-board-and-weather).

### Message board

A widget with one note in large letters that you can change from a phone.

More about it: [Room and studio widgets](../design/room-widgets.md#moon-and-sun-message-board-and-weather).

### Weather forecast

A widget with the temperature, the sky and the coming hours. It asks the internet only when you allow it.

More about it: [Room and studio widgets](../design/room-widgets.md#moon-and-sun-message-board-and-weather).

### Audio scope

A widget that moves with the music: a turning record, a ring of bars, a ribbon or two needles.

Also: Vinyl platter, Radial spectrum, Oscilloscope ribbon.

More about it: [Room and studio widgets](../design/room-widgets.md).

### System HUD

A widget with four arcs that show how busy this computer is.

More about it: [Room and studio widgets](../design/room-widgets.md).

### Kinetic lyrics

A widget that shows the words of the song that plays, line by line.

More about it: [Room and studio widgets](../design/room-widgets.md).

### Split flap

A clock face like an old station board: a tile flips over when its number changes.

More about it: [Clocks](../design/clocks.md#more-on-each-face).

### Sun horizon

A clock face that shows today's path of the sun, and where the sun is on it now.

More about it: [Clocks](../design/clocks.md#more-on-each-face).

### Bauhaus clock

A clock face like a poster: one very large hour with a wedge that turns behind it.

More about it: [Clocks](../design/clocks.md#more-on-each-face).

### Word clock

A clock face that lights up the words of the time, to the nearest five minutes.

More about it: [Clocks](../design/clocks.md#more-on-each-face).

### Orbit clock

A round clock face with two hands, whose ring of dots counts the minute down.

More about it: [Clocks](../design/clocks.md#more-on-each-face).

### Pulse clock

A clock face with large digits and a colon that ticks; a row of dots counts the minute down.

More about it: [Clocks](../design/clocks.md#more-on-each-face).

### Retro LCD

A style pack in amber and teal, like the screen of an old pocket calculator.

More about it: [Style packs](../design/style-packs.md).

### Ink on paper

A style pack in warm brown, made for pale walls.

More about it: [Style packs](../design/style-packs.md).

### Horology

A style pack in pale gold and brass on black, like a watchmaker's dial.

More about it: [Style packs](../design/style-packs.md).

### Synthwave

A style pack in ice white with a violet and magenta glow.

More about it: [Style packs](../design/style-packs.md).

### Mote

A small creature of light that lives on your wall. It walks a path you draw, or along the shelves the scan found.

Also: Mote Pet.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md#mote-the-pet).

### creature

Something that lives on your wall: Mote the pet, or an object that looks solid.

Also: Wall Residents.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md).

### 3D illusion

An object drawn so that it looks solid from one seat, as if it stood in front of the wall or behind it.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md#3d-illusions).

### viewpoint

The seat a 3D illusion is drawn for. From there it looks solid.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md#3d-illusions).

### 3D Globe

A 3D illusion: a turning ball with bands round it.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md#3d-illusions).

### Recessed Box Hole

A 3D illusion: a hole that seems to go into the wall.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md#3d-illusions).

### Floating 3D Sprite

A 3D illusion: a glowing shape that seems to hang in front of the wall.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md#3d-illusions).

### waypoint

A point on the path Mote walks. Drag it to move the path.

More about it: [Mote and 3D illusions](../design/creatures-and-illusions.md#mote-the-pet).

### camera as content

The camera's live picture, shown on a surface like any other content.

Also: Live camera, Layered camera.

More about it: [The camera as content](../design/camera-as-content.md).

### Spout

A Windows way for one program to hand its live picture to another, with no file in between. lumap can show what a game or TouchDesigner draws.

More about it: [Images, video and other content](../design/media.md).

### Syphon

The Mac's counterpart of Spout. lumap does not have it yet.

More about it: [System requirements](requirements.md#not-supported-yet).

### strobe

Light that flashes fast. It can cause a seizure in some people: ask everybody in the room first.

More about it: [Images, video and other content](../design/media.md).

## Blending

### edge blending

Where two projectors overlap, each fades out across the overlap, so you do not see where one ends and the other begins.

Also: Suggest blends.

More about it: [Edge blending](../rig/edge-blending.md).

### blend gamma

A number that matches the fade to how a projector turns numbers into light, so the overlap is as bright as the rest.

Also: Gamma match.

More about it: [Edge blending](../rig/edge-blending.md).

## The camera and the room

### camera

A webcam, or a phone, that sees the wall. With it lumap can scan the room, check the picture and react to people.

More about it: [The camera](../rig/camera.md).

### Camera card

The part of Rig where you choose the camera, look through it and scan the room.

More about it: [The camera](../rig/camera.md).

### phone camera

A phone that Windows or an app shows to the computer as if it were a webcam.

Also: virtual camera.

More about it: [A phone as the camera](../rig/phone-camera.md).

### Phone Link

The Windows app that links your phone to the computer. lumap reads the phone's battery through it.

More about it: [Device status and now playing](../design/status-and-now-playing.md#more-on-device-status).

### action camera

A small sports camera that makes its own Wi-Fi network. lumap can use its picture.

More about it: [An action camera over Wi-Fi](../rig/action-camera.md).

### USB tether

A phone sharing its internet connection with the computer through a cable.

Also: USB tethering.

More about it: [An action camera over Wi-Fi](../rig/action-camera.md).

### exposure

How bright a camera takes its picture. Lower it when the lit wall comes out as plain white.

More about it: [An action camera over Wi-Fi](../rig/action-camera.md).

### clipped

So bright in a photo that it is plain white, with nothing left to read.

More about it: [How a scan works](../rig/scan-details.md#how-the-scan-checks-itself).

### washed out

A picture that daylight makes so pale that the projector's light hardly shows in it.

More about it: [Scan in daylight](../rig/scan-daylight.md).

### glare

A shiny patch that throws the projector's light straight back, so it dazzles and the camera cannot read it.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### lag

How far the camera's picture runs behind what the projector shows. lumap measures it and waits that long before it takes a photo.

More about it: [Several cameras](../rig/several-cameras.md).

### second view

Another camera that joins every scan, for the parts of the wall the main camera cannot see.

More about it: [Several cameras](../rig/several-cameras.md#what-each-camera-is-for).

### Film only

A job for an extra camera that is kept with the show. Nothing uses it yet.

More about it: [Several cameras](../rig/several-cameras.md#what-each-camera-is-for).

### Audience view

A camera put where the audience sits, so that a picture across the whole room lines up from there.

More about it: [Looks right from the audience's seat](../interactive/audience-view.md).

### audience seat

A place in the room you saved by taking a photo from it. A 3D illusion can be drawn for it.

Also: I watch from here.

More about it: [Several cameras](../rig/several-cameras.md#what-each-camera-is-for).

### walkaround

A view of the room built from one camera that you carry to several places.

More about it: [Several cameras](../rig/several-cameras.md#walkaround).

### place by light

A helper for putting up a second camera: the projector lights what the first one could not see, and you move the new camera until it sees it.

More about it: [Several cameras](../rig/several-cameras.md#place-by-light).

### blind spot

A part of the wall the camera cannot see, because something stands in front of it.

More about it: [Several cameras](../rig/several-cameras.md).

### scan

The projectors show stripes, the camera photographs them, and lumap learns where every dot of light lands in your room.

Also: Scan the room.

More about it: [Scan the room](../rig/scan.md).

### stripes

The black and white patterns a projector shows during a scan. The camera reads them to learn where each part of the picture lands.

More about it: [How a scan works](../rig/scan-details.md).

### careful scan

A slower scan that takes each photo with more care and reads fainter stripes, for a room in daylight.

More about it: [Scan in daylight](../rig/scan-daylight.md).

### Quick Scan

The first tab of the Calibration Studio: it checks the camera and the projectors, then scans the room.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### Calibration Studio

One window for scanning the room and for the checks you run afterwards.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### calibration

Working out exactly where every dot of a projector's picture lands in the room. In lumap the scan does it.

Also: calibrate, calibrated.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### Pre-Flight Check

What lumap looks at before a scan: is the camera awake, and is every projector on its display?

Also: Pre-Flight.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### close-up

A second, closer look that the scan takes at places it could not read well.

Also: Scan closer, Sharpen unsure spots.

More about it: [How a scan works](../rig/scan-details.md#how-the-scan-checks-itself).

### relief

The shape of the wall: what stands out from it and what lies behind, as the scan measured it.

More about it: [Scan the room](../rig/scan.md#what-it-found).

### reveal

The sweep of light after a scan that draws the edges and surfaces lumap found onto the real wall, so you can see whether they sit right.

More about it: [Scan the room](../rig/scan.md#what-it-found).

### projector drift

A projector or the camera has moved a little since the scan, so the pictures no longer sit where they did.

Also: Check projector drift, drift check.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### alignment check

The camera measures how far the edge of each surface is from the real edge, and lumap can put it right.

Also: Check alignment.

More about it: [Check the alignment](../rig/alignment.md).

### Check position

Shows white and black on one projector to see whether it still stands where the scan found it.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### Check glare

Photographs the wall and lists the places that dazzle and the light that lands outside your surfaces.

More about it: [The Calibration Studio](../rig/calibration-studio.md).

### Re-fit

A button after a projector moved: it shifts your surfaces by as much as the projector moved.

More about it: [Check the alignment](../rig/alignment.md#when-the-projector-moves-later).

### Redesign

A button after a projector moved: it offers a new place for each piece that no longer lands on its own face of the wall.

More about it: [Check the alignment](../rig/alignment.md#when-the-projector-moves-later).

### Hand to lab

Copies a note about how a projector moved, for somebody who drives lumap from a script.

More about it: [Check the alignment](../rig/alignment.md#when-the-projector-moves-later).

### room spot

A saved set-up of one room (where the projectors stand, the scans and the surfaces) that you can bring back or take to another computer.

Also: Saved room spots, Room mappings.

More about it: [Room spots](../rig/room-spots.md).

### Whole room

A view in Design that shows the surfaces of every scanned projector over the camera's photo of the room.

More about it: [The whole room](../design/whole-room.md).

### room view

One picture laid over the whole room as the camera sees it, so it runs on from one projector to the next.

Also: Design on the room.

More about it: [Design on the room](../design/design-on-the-room.md).

### focus map

Colours on the canvas that show where each projector is sharp and where it is soft. Put words where it is sharp.

More about it: [Focus map and room realism](../design/focus-map.md).

### Simulate room optics

Draws the canvas the way the room really shows it, with the blur and the shadows. The projectors stay as they are.

More about it: [Focus map and room realism](../design/focus-map.md#focus-optics-and-room-features).

### room features

The ledges, corners and cluttered places the scan found, which effects and pieces can use.

More about it: [Room effects](../design/room-effects.md).

### ledge

The top edge of something that stands out from the wall, such as a shelf or a door frame. Snow settles on it, and Mote walks along it.

Also: lip.

More about it: [Room effects](../design/room-effects.md).

### depth step

A place where the wall suddenly goes back or comes forward, such as the side of a cupboard.

Also: depth edge.

More about it: [Room effects](../design/room-effects.md).

### keep-dark clutter

A busy place, such as a full shelf, that looks bad with light on it, so lumap keeps its effects off it.

More about it: [Room effects](../design/room-effects.md).

### unreached shadow

A part of the wall the projector cannot light, because something stands in the way.

More about it: [Focus map and room realism](../design/focus-map.md#where-the-light-cannot-reach).

## Effects that follow your room

### Snow that settles

A room effect: snow falls down the wall and comes to rest on the real shelves and frames.

More about it: [Room effects](../design/room-effects.md).

### Relief contours

A room effect: thin lines, like those on a map, over whatever stands out from the wall.

More about it: [Room effects](../design/room-effects.md#light-and-relief).

### Tesla arcs

A room effect: lightning jumps between the corners and shelves of the room.

More about it: [Room effects](../design/room-effects.md#light-and-relief).

### Kintsugi

A room effect: waves of molten gold run along the room's edges.

More about it: [Room effects](../design/room-effects.md#light-and-relief).

### Shadow portals

A room effect: the edges of the projector's shadows burn and shed sparks.

More about it: [Room effects](../design/room-effects.md#light-and-relief).

### Cascade and pool

A room effect: water runs down the wall, gathers on the shelves and pours off their ends.

More about it: [Room effects](../design/room-effects.md#settings-and-the-physics-effects).

### Bioluminescent overgrowth

A room effect: glowing vines grow out of the shadows and creep along the real edges.

More about it: [Room effects](../design/room-effects.md#settings-and-the-physics-effects).

### Room wave tank

A room effect: the wall becomes water, and its waves bounce off the room's edges.

More about it: [Room effects](../design/room-effects.md#settings-and-the-physics-effects).

### Perching fireflies

A room effect: fireflies settle on the shelves and in the corners, and come to flash together.

More about it: [Room effects](../design/room-effects.md#settings-and-the-physics-effects).

### Letters

A room effect: your words, written in light in the room.

More about it: [Room effects](../design/room-effects.md).

### Paint with light

Draw on the wall with a phone torch, a laser or a glow stick; the camera follows it.

More about it: [Room effects](../design/room-effects.md).

### Paint with your hand

Draw on the wall with your fingers: pinch to draw, open your hand to stop, make a fist to clear.

More about it: [Paint and grab with your hand](../interactive/hands.md).

### Edges of the room

The room's real edges, drawn as lines of light, as content for a picture across the room.

More about it: [Design on the room](../design/design-on-the-room.md).

### Audio reactivity

How strongly an effect moves with the music.

More about it: [Room effects](../design/room-effects.md#settings-and-the-physics-effects).

## Looks

### Astrolabe vault

A look. Coffered obsidian-and-gold alcove with a floating kinetic astrolabe. Built for upper door panels and recesses.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Kyoto rain window

A look. Recessed dark-bronze midnight garden window with falling rain streaks and warm lantern bokeh.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Cathedral corridor

A look. Receding obsidian and brushed-gold Art-Deco arches for tall narrow doors and panels.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Kintsugi moon

A look. Rotating 3D volcanic moon sphere fractured with glowing champagne-gold seams. Great on bowls, globes, or domes.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Cove molding

A look. Dual warm gold and cyan light filaments tracing a dark recessed frame perimeter.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Water caustics

A look. Shimmering dual-phase underwater light caustics for under-counter coves, floors, and ceilings.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Cartographer compass

A look. Gilded navigational star rose and slowly rotating degree rings.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Abyssal hallway

A look. Submerged titanium underwater corridor with sweeping turquoise god-rays. Built for hallways and deep doorways.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Orbital airlock

A look. Spacecraft cupola bay overlooking Earth's blue atmospheric limb and drifting stars.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Escher stairwell

A look. Impossible dark-basalt and brushed-brass stairwell bathed in wandering amber torchlight.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Bioluminescent jelly

A look. Translucent sapphire-and-gold deep-sea jellyfish pulsing on pitch black for floating spatial depth.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Monolith rift

A look. Fractured obsidian wall splitting open with molten gold energy and levitating rock shards.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Floating Saturn

A look. Side-lit ringed gas giant isolated on pitch black. Great for lamps, domes, and suspended walls.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Nocturnal alley

A look. Rain-slicked stone alleyway with glowing lanterns and misty distant headlights.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Tesseract prism

A look. Suspended crystal-and-brass 4D prism casting rotating spectral caustics.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Clockmaker workshop

A look. Hand-painted arched wooden clockmaker window bathed in warm amber astrolabe lantern light.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Neon subway portal

A look. Graphic-novel ink & halftone midnight subway arch bursting with cyan-and-magenta energy.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Paper-cut forest

A look. Backlit layered French paper-cut shadow theater forest with rising golden origami cranes.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Ukiyo-e torii storm

A look. Woodblock-inspired surging Prussian ocean waves around a vermilion torii gate with gold-leaf lightning.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Cathedral stained glass

A look. Jewel-toned Baroque Gothic cathedral rose & lancet window swept by prismatic constellations.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Lantern attic village

A look. Cozy handcrafted miniature nocturnal cobblestone village glowing with warm attic lanterns and fireflies.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Cafe wall

A look. Sliding high-contrast tiles whose straight grey mortar lines appear to tilt and sway from any angle.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Barber pole

A look. Diagonal ribbons with amber seams that appear to climb endlessly up narrow panels.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Infinite shaft

A look. Stepped amber and periwinkle frames falling continuously into deep perspective.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Spinning column

A look. Kinetic-depth rotating cylinder of dots that flips spin direction as you watch.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Stepping feet

A look. Amber and periwinkle blocks gliding at the exact same speed while seeming to step in turns.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Lilac chaser

A look. Ten soft rose discs around a cross; stare at the centre to conjure a vivid green afterimage.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Waterfall drift

A look. Flowing indigo ripples that pause beside an amber dot to trigger an upward motion aftereffect.

More about it: [Looks](../design/looks.md#scenes-and-illusions).

### Edge chase

A look. A light running round the edge of a box, a door or a screen.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Neon outline

A look. A breathing neon border. Map one surface per object.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Scanner

A look. A light bar sweeping across, then down. Good on a building front.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Breathing bricks

A look. A brick wall that breathes in waves. Line the courses up with real ones.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Night windows

A look. Windows lighting up and going dark, like a building at night.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Tetris

A look. Blocks falling and stacking up a wall.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Wire cube

A look. A rotating wireframe cube. Best on a flat, square surface.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Topo contours

A look. Contour lines of a drifting relief map on black, a bright line every fourth. Calm on a wall or a floor.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Bauhaus grid

A look. Primary-coloured circles, quarter discs and frames turning in a grid. Line the cells up with tiles or panels.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Sun shafts

A look. Warm shafts of light fanning down from above, dust drifting in them. For a tall wall or a stairwell.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### CRT phosphor

A look. An old green screen with scanlines and a rolling band. Put it on a box, a frame or a monitor-sized panel.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Kinetic moire

A look. Two sets of fine rings drifting past each other in a slow moire. Best on a flat, sharp surface.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Rain on glass

A look. Ripples spreading across the surface.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Campfire

A look. Flames rising up a wall or a column.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Northern lights

A look. Slow curtains of light. Calm, for a ceiling or a dome.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Starfield

A look. Twinkling stars drifting slowly. Works on any dark surface.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Hearth embers

A look. A low bed of smouldering coals with sparks curling up on black. For a fireplace, a hearth or a low wall.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Solar nebula

A look. A swirling magenta-and-gold gas cloud round a bright star. For a ceiling, a dome or a round surface.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Ink flow

A look. Luminous tendrils of ink unfurling and sinking slowly through black water.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Disco floor

A look. Tiles flashing on the beat, two per second.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Kaleido

A look. A turning kaleidoscope. Centre it on a round surface.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Laser lissajous

A look. Laser ribbons tracing turning Lissajous figures over a fan of rays that flares on the beat when it moves with the music.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Anniversary

A look. Soft hearts drifting up the wall, beating together. For an anniversary or a first dance.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Candlelight

A look. One tapered candle flame in a soft warm halo, flickering slowly. For a dinner table or an alcove.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Cherry blossoms

A look. Cherry blossom petals tumbling across the dark. For spring, a garden party or a wedding.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Sky lanterns

A look. Sky lanterns rising at three depths, their flames flickering. For an autumn evening or a festival.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Frost crystal

A look. A six-fold frost crystal growing its branches and melting back. For winter, on a window or a round surface.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Plasma

A look. Classic flowing plasma.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

### Radar

A look. A radar sweep, green on black.

More about it: [Looks](../design/looks.md#edges-walls-nature-and-the-rest).

## Between shows

### between shows

The time when lumap runs but no show does. The ambient scene fills it.

More about it: [The ambient scene](../ambient/room-switch.md).

### ambient scene

What the room shows when no show runs: pieces on the surfaces, a sound, the light on the controller.

Also: Ambient content.

More about it: [The ambient scene](../ambient/room-switch.md).

### Auto Between Shows

The setting of the room's switch with which the ambient scene comes by itself when the room is quiet, and goes when a show starts.

More about it: [The ambient scene](../ambient/room-switch.md#the-switch).

### On Now

The setting of the room's switch that puts the ambient scene on the wall straight away.

More about it: [The ambient scene](../ambient/room-switch.md#the-switch).

### piece

One thing in the ambient scene, sitting on one surface: a clock, a look, a widget.

More about it: [Pieces and the room canvas](../ambient/pieces.md).

### Pieces on your wall

The small picture of your room in the Ambient workspace, where you drag clocks and looks onto surfaces.

Also: room canvas.

More about it: [Pieces and the room canvas](../ambient/pieces.md#the-room-canvas).

### Backdrop

A piece that lies behind the others and goes dim behind clocks and notifications, so they can be read.

Also: Piece backdrop.

More about it: [Pieces and the room canvas](../ambient/pieces.md#the-piece-inspector).

### atmosphere

A whole ambient scene in one click: a look behind everything, a clock or two, a sound and the room lamp's colour.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Warm room

An atmosphere with a fire: warm light and its sound.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Desk focus

An atmosphere for working, with a quiet hum.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Calm night

An atmosphere for the night, with the sounds of a garden.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Rainy day

An atmosphere with rain on the window.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Sunlit loft

An atmosphere with shafts of sunlight by day and a star cloud by night, which follows the real sun.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Vinyl listening room

An atmosphere for records: a turning disc, the words of the song and a lamp that swells with the music.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Breath and sanctuary

An atmosphere for slow breathing: a flower of light that opens and closes, and a lamp that breathes with it.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Studio telemetry

An atmosphere for a studio: a big clock, how busy the computer is and your status tiles.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Fireside and seasons

An atmosphere with glowing coals and the season over them: blossoms, lanterns or frost.

More about it: [Atmospheres](../ambient/atmospheres.md).

### Morning wind

One of lumap's own sounds: a breeze, and birds now and then.

More about it: [Atmospheres](../ambient/atmospheres.md).

### day part

One of eight parts of the day, such as morning or dusk. A piece can show in one of them, or all day.

More about it: [Parts of the day](../ambient/day-parts.md).

### golden hour

The part of the day before dusk, from 16 to 18, or around today's real sunset.

More about it: [Parts of the day](../ambient/day-parts.md).

### Follow real sun

Moves the parts of the day with today's real sunrise and sunset where you are.

More about it: [Parts of the day](../ambient/day-parts.md#follow-the-real-sun).

### Preview an hour

Shows how the ambient scene looks at another hour of the day, without waiting for it.

More about it: [Parts of the day](../ambient/day-parts.md#see-another-hour-now).

### Adapt to room light

Makes the pieces bolder in a bright room, and softer and warmer after dark.

More about it: [Pieces and the room canvas](../ambient/pieces.md#easy-to-see-by-day-and-by-night).

### Check legibility

Looks for pieces that spill past their surface, words too small or too blurred to read, and light smeared over a ledge.

More about it: [Pieces and the room canvas](../ambient/pieces.md#easy-to-see-by-day-and-by-night).

### presence

lumap watching the camera for movement, to wake or dim the ambient scene when people come and go.

More about it: [Presence and the manual override](../ambient/presence.md).

### manual override

You changed the room by hand, so lumap stops changing it by itself until you press Resume Auto.

Also: Resume Auto.

More about it: [Presence and the manual override](../ambient/presence.md#the-manual-override).

### automation

A rule that does something by itself when something else happens: the doorbell rings, and the wall says so.

Also: IFTTT.

More about it: [Automations](../ambient/automations.md).

### blueprint

A ready-made automation. Add it and lumap fits it to your show.

More about it: [Automations](../ambient/automations.md#starting-from-a-blueprint).

### trigger

What starts an automation: a time, a notification, somebody coming in.

More about it: [Automations](../ambient/automations.md#triggers).

### cooldown

How long an automation waits before it may run again.

More about it: [Automations](../ambient/automations.md#the-card).

### live trace

The line under an automation that says what it did last, and why it did or did not run.

More about it: [Automations](../ambient/automations.md#the-card).

### Wall toast

A short message that shows on the wall for a few seconds and goes.

More about it: [Automations](../ambient/automations.md#actions).

### topic

The name a message to lumap goes by, such as doorbell, so that an automation can wait for that message only.

More about it: [Automations](../ambient/automations.md#triggers).

### webhook

A web address that another service calls when something happens, so that lumap hears of it.

More about it: [Automations](../ambient/automations.md#let-another-service-start-a-rule).

### notification

A message from the computer or the phone, such as a new mail. lumap can show it on the wall.

More about it: [Notifications on the wall](../ambient/notifications.md).

### Notifications banner

Shows the computer's notifications on the wall as they arrive: large letters that scroll past twice and go.

More about it: [Notifications on the wall](../ambient/notifications.md#the-banner).

### Notifications glow

A glow on the wall when a notification arrives, for places too far away to read words.

More about it: [Notifications on the wall](../ambient/notifications.md#the-glow).

### soundscape

The sound of the ambient scene: a fire, rain on the window, or a file of your own.

Also: ambient sound.

More about it: [Ambient sound](../ambient/sound.md).

### spatial sound

A sound that comes from one place on the wall: quieter and duller the farther that place is from you.

Also: Near to far.

More about it: [Ambient sound](../ambient/sound.md).

### drone

One long, steady note under everything else. The tanpura is an Indian string instrument that plays it.

Also: Tanpura drone.

More about it: [Ambient sound](../ambient/sound.md).

### Room Lamp

The light on your game controller, used as a small lamp that glows with the room.

More about it: [The room lamp](../ambient/room-lamp.md).

### lamp

A game controller that stands in the room and lights it.

More about it: [Controllers as lamps](../ambient/controller-lamps.md).

### Controller Lamp

The part of the Room Lamp panel that says what the light on your game controller does: Follow Show, Ambient Glow, Light Bridge or Lamp Off.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### Follow Show

The controller's light takes the colour of the show: what the cues, OSC or the Shade buttons give it.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### Ambient Glow

The controller glows one calm shade while the ambient scene is up. A show's cues still take it over.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### Light Bridge

Light leaves your wall, slides into your game controller, and comes back out onto the wall. It plays while the ambient scene is up, once the camera has found the controller.

More about it: [The room lamp](../ambient/room-lamp.md#light-bridge).

### Lamp Off

The controller's light stays dark, except for a flash from a game or a notification.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### Solar Sun

The controller's colour walks through the day with the sun, from dawn to night.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### Fixed shade

The controller keeps one colour while the ambient scene is up.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### Hold my shade

Keeps the shade you picked between shows as well, instead of going over to the ambient glow. A show's cues still change it.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### Glow through shows

Keeps the calm glow, or the Light Bridge, going while a show runs, instead of giving the light to the cues.

More about it: [The room lamp](../ambient/room-lamp.md#what-the-controller-light-does).

### breath pacer

A flower of light that opens and closes to breathe along with. The controller's light, and a soft rumble, can follow it.

Also: Paced breath, Feel each breath.

More about it: [The room lamp](../ambient/room-lamp.md#breathing-and-flashes).

### Keep the room running

Makes the room come back by itself when the computer restarts, with the show and the ambient scene on the wall.

More about it: [Keep the room running](../ambient/after-a-restart.md).

### watchdog

A guard inside lumap that starts it again if the picture stops.

More about it: [Keep the room running](../ambient/after-a-restart.md).

### Eco

Saves the laptop's battery by dimming the controller and slowing the editor. The projectors keep their full speed.

Also: Eco mode, Always Eco.

More about it: [Power and battery](../ambient/power.md).

### Energy Saver

The Windows switch that saves the battery. lumap can save power whenever it is on.

More about it: [Power and battery](../ambient/power.md).

## Games and people

### Game Mode

Plays a game on your wall: one of lumap's own, or one you made in Unity, Godot or another engine.

More about it: [Game Mode and Room Breaker](../interactive/game-mode.md).

### Room Breaker

A built-in game: break the bricks on your walls with a ball, then get through the locked door.

More about it: [The built-in room games](../interactive/room-games.md#room-breaker).

### Light Chase

A built-in game: a light runs from surface to surface, and you catch it.

More about it: [The built-in room games](../interactive/room-games.md#light-chase).

### Echo the Room

A built-in game: your surfaces flash one after another, and you repeat the order.

More about it: [The built-in room games](../interactive/room-games.md#echo-the-room).

### Cool Wall

A built-in game: your surfaces heat up, and you must stand on one that stayed cool.

More about it: [The built-in room games](../interactive/room-games.md#cool-wall).

### Paint the Room

A built-in game: flood the walls with your colour. Whoever holds the most wall wins.

More about it: [The built-in room games](../interactive/room-games.md#paint-the-room).

### Beat Catch

A built-in game played to the beat of the music.

More about it: [The built-in room games](../interactive/room-games.md#beat-catch).

### Mote Fetch

A built-in game of fetch with Mote, the wall's pet.

More about it: [The built-in room games](../interactive/room-games.md#mote-fetch).

### game difficulty

How fast and how forgiving the games are: Chill is for anyone, Normal is in between, Arcade is the fastest.

Also: Chill, Arcade.

More about it: [Game Mode and Room Breaker](../interactive/game-mode.md).

### player seat

A player's place in a game, with its own colour. A controller takes the first free one by itself.

More about it: [Players and their controllers](../interactive/players.md#seats-and-colours).

### companion

A face on your wall that an AI of your own can move, speak through and show messages with. It looks for places where it can be read.

Also: AI Companion.

More about it: [AI Companion](../interactive/companion.md).

### dead zone

A place you tell the AI Companion to stay out of. (How far a stick must move is the deadzone.)

More about it: [AI Companion](../interactive/companion.md).

### SafeMap

The AI Companion's map of the places on the wall where it can be read: sharp, lit and tidy, and not one you blocked.

More about it: [The companion API](../developers/companion.md).

### wake word

The word that makes the companion listen, so that it ignores everything else it hears.

More about it: [AI Companion](../interactive/companion.md).

### TTS

Text to speech: the computer reads words out loud.

More about it: [AI Companion](../interactive/companion.md).

### speech-to-text

A program that writes down what you say.

More about it: [AI Companion](../interactive/companion.md).

### Co-Pilot

A helper inside lumap: ask for a change in your own words, see it first, then approve it.

More about it: [Co-Pilot](../interactive/co-pilot.md).

### Claude

The AI made by Anthropic that answers as the Co-Pilot.

More about it: [Co-Pilot](../interactive/co-pilot.md).

### API key

The password with which lumap may ask an AI company's service something. What is used under it is charged to the account it belongs to.

More about it: [Co-Pilot](../interactive/co-pilot.md).

### API

The door through which one program asks another to do something.

More about it: [Co-Pilot](../interactive/co-pilot.md).

### zone

A part of the camera's picture that lumap watches for movement. Somebody walking into it can press GO or move a fader.

More about it: [Zones and gestures](../interactive/zones-and-gestures.md).

### gesture

A sign you make with your hand, such as a pinch, a fist or thumbs up, that the camera sees.

More about it: [Zones and gestures](../interactive/zones-and-gestures.md).

### pinch

Thumb and finger together. It draws, or grabs a corner on the wall.

More about it: [Paint and grab with your hand](../interactive/hands.md).

### Camera learn

Ties a place in the camera's picture, or a sign of your hand, to a control in lumap.

More about it: [Zones and gestures](../interactive/zones-and-gestures.md).

### hand model

The file that teaches lumap what a hand looks like. It runs on your computer and sends nothing out.

More about it: [Paint and grab with your hand](../interactive/hands.md).

## Running the show

### cue

A stored state of the whole show: every surface's strength, the master, the room lamp. Store this look makes one.

More about it: [Cues and GO](../perform/cues.md).

### fade

The seconds a cue takes to arrive from the one before.

More about it: [Cues and GO](../perform/cues.md).

### GO

The button, and Space, that fades to the next cue.

More about it: [Cues and GO](../perform/cues.md).

### follow-on

A cue that starts by itself when the one before has finished, so the list of cues runs itself.

More about it: [A list that runs itself](../perform/self-running-list.md).

### GO guard

The seconds after a GO during which another GO is ignored, so a doubled press does not skip a cue.

More about it: [Cues and GO](../perform/cues.md).

### countdown

A clock on the projectors that counts down to the first cue.

More about it: [The Perform console](../perform/console.md#greyed-out-buttons-and-the-countdown).

### safety bus

The bar across the top of Perform with the buttons that must always work: GO, Back, Stop all and Panic blackout.

More about it: [The Perform console](../perform/console.md).

### master

One slider for the brightness of the whole show.

More about it: [The Perform console](../perform/console.md).

### blackout

Everything dark at once, until you lift it. The B key does it.

More about it: [Cues and GO](../perform/cues.md).

### show mode

The locked state you run a show in: every projector is open, nothing can be edited by accident, and the controllers work.

More about it: [Go live](../perform/go-live.md).

### Go live

Checks the show, then starts show mode.

More about it: [Go live](../perform/go-live.md).

### LIVE LOCK

The bar across the top of the screen in show mode.

More about it: [Go live](../perform/go-live.md).

### setlist

A saved list of shows that play one after another.

Also: Show playlist.

More about it: [Setlists](../perform/setlists.md).

### crossfade

One thing fades out while the next fades in.

More about it: [Music](../perform/music.md).

### BPM

Beats per minute: how fast the music is.

More about it: [The show maker](../perform/show-maker.md).

### tempo

How fast the music is, counted in beats per minute.

More about it: [The show maker](../perform/show-maker.md).

### bar

A group of beats, four in most songs: the place where you would start counting one again.

More about it: [The show maker](../perform/show-maker.md).

### Tap BPM

Tap along with the music and lumap works out how fast it is.

More about it: [The show maker](../perform/show-maker.md).

### show maker

Builds a whole show by itself from your surfaces and your songs. You can change everything afterwards.

Also: Make the show.

More about it: [The show maker](../perform/show-maker.md).

### hits

Short flashes of light that the show maker puts on the strong beats of a song.

More about it: [The show maker](../perform/show-maker.md).

### Beat & energy

The card that draws a song as columns, one for each bar, as tall as the bar is loud.

More about it: [The show maker](../perform/show-maker.md).

### recording

A film of your wall, taken through the camera while the show runs, with its music.

Also: Record show.

More about it: [Record the show](../perform/recording.md).

### take

One recording of the show. Each one gets the next number.

More about it: [Takes and beat cut](../perform/beat-cut.md).

### beat cut

A shorter film that lumap cuts from a recording, on the bars of the music.

More about it: [Takes and beat cut](../perform/beat-cut.md).

### sync flash

Half a second of light at the start of a take, by which lumap lines up the films of several cameras.

More about it: [Record the show](../perform/recording.md).

## Control and connections

### phone remote

A page on your phone that runs the show. Scan the code in Perform's Control tab to open it.

More about it: [Phone remote](../interactive/phone-remote.md).

### QR code

The square of dots you point a phone's camera at to open the phone remote.

More about it: [Phone remote](../interactive/phone-remote.md).

### PIN

A number you type into the phone when you cannot scan the code. (A point marked on a surface is a pin.)

Also: Pairing PIN.

More about it: [Phone remote](../interactive/phone-remote.md).

### Full remote

The phone link that opens everything.

More about it: [Phone remote](../interactive/phone-remote.md).

### Show operator

A phone link for the person who runs the cues. It cannot change the room or the games.

More about it: [Phone remote](../interactive/phone-remote.md).

### Room remote

A phone link for the ambient scene, the lamp and the companion. It cannot run the cues.

More about it: [Phone remote](../interactive/phone-remote.md).

### Guest remote

A phone link you can give to visitors: the room lamp and the game pad, nothing else.

More about it: [Phone remote](../interactive/phone-remote.md).

### Game pad

A phone link that turns the phone into a game controller.

More about it: [Phone remote](../interactive/phone-remote.md).

### Hold to talk

A button you keep pressed while you speak, so nothing listens the rest of the time.

Also: Push to talk.

More about it: [Phone remote](../interactive/phone-remote.md).

### Screen stays on

The phone remote keeping the phone's screen awake, so you need not unlock it in the middle of a show.

More about it: [Phone remote](../interactive/phone-remote.md).

### self-signed certificate

The proof a web page shows of who it is. lumap makes its own, so the phone warns once.

Also: certificate.

More about it: [Phone remote](../interactive/phone-remote.md).

### VPN

A private tunnel over the internet. While one is on, a phone on your Wi-Fi may not reach the computer.

Also: Tailscale.

More about it: [Phone remote](../interactive/phone-remote.md).

### firewall

The part of Windows that decides which devices may reach a program. It asks once: allow lumap on private networks.

More about it: [Phone remote](../interactive/phone-remote.md).

### WSL

Windows tools for programmers that add network addresses a phone cannot use. lumap leaves those out.

Also: Docker, Hyper-V.

More about it: [Phone remote](../interactive/phone-remote.md).

### OSC

Small messages that show programs send each other over the network, such as "master to half". lumap can take them and send them.

More about it: [OSC and MIDI](../perform/control.md#osc).

### OSC feedback

lumap sending every change back, so the sliders on a tablet or a fader box follow the show.

More about it: [OSC and MIDI](../perform/control.md#osc).

### OSC address

The name of one control in lumap, such as /cue/go. Send a message to it and that control moves.

Also: parameter address.

More about it: [OSC addresses](osc.md).

### port

A numbered door of the computer. A program that sends to lumap must use the number lumap listens on.

Also: OSC port.

More about it: [OSC and MIDI](../perform/control.md#osc).

### IP address

The number by which a computer is found on your network. 127.0.0.1 always means this computer itself.

Also: 127.0.0.1.

More about it: [OSC and MIDI](../perform/control.md#osc).

### hex colour

A colour written as six letters and numbers for red, green and blue, such as #F5A524 for amber.

More about it: [OSC and MIDI](../perform/control.md#osc).

### TouchOSC

An app for a tablet or phone on which you build your own page of buttons and sliders. Lemur is another.

Also: Lemur.

More about it: [OSC and MIDI](../perform/control.md#osc).

### QLab

A Mac program that theatres use to run sound, light and film from one list.

More about it: [OSC and MIDI](../perform/control.md#osc).

### Bitfocus Companion

A program for boxes of little buttons with pictures on them, such as the Stream Deck. It is not lumap's AI Companion.

Also: Stream Deck.

More about it: [OSC and MIDI](../perform/control.md#osc).

### MIDI

The language of music keyboards and fader boxes. lumap can follow such a box's buttons and faders.

More about it: [OSC and MIDI](../perform/control.md#midi-learn).

### MIDI learn

Ties a real fader or button to a control in lumap: pick the control, then move the fader.

More about it: [OSC and MIDI](../perform/control.md#midi-learn).

## For developers

### Stage Kit

The files lumap writes for somebody who makes a game for your room: where every surface is, and what it is for.

More about it: [The game kit](../developers/game-kit.md).

### stage.json

The file that tells a game where every surface in the room is, how big it is and what it is for.

More about it: [The game kit](../developers/game-kit.md#stagejson-version-2).

### surface role

What a surface is for in a game: a wall, a door, a portal. lumap guesses it from the surface's name.

More about it: [The game kit](../developers/game-kit.md).

### baked warp

A projector's shape saved as a picture, so that a game can fit your wall without lumap running.

More about it: [The game kit](../developers/game-kit.md).

### RenderTexture

Unity's word for a picture that a camera in the game draws into, instead of the screen.

More about it: [The game kit](../developers/game-kit.md).

### Vision OSC

Messages lumap sends to your game about where people and hands are.

More about it: [OSC addresses](osc.md#what-lumap-sends-to-a-game).

### Unity

A program for making games. Unreal and Godot are others.

Also: Unreal, Godot.

More about it: [Unity, step by step](../developers/unity.md).

### URP

Unity's two newer ways of drawing a scene are called URP and HDRP. You chose one when you made the Unity project.

Also: HDRP.

More about it: [The game kit](../developers/game-kit.md).

### KlakSpout

A free add-on that lets a Unity game send its picture over Spout.

More about it: [Unity, step by step](../developers/unity.md).

### the lab

A way to drive the whole editor from a script on the same computer.

Also: lab service, lumap --lab.

More about it: [The lab](../developers/lab.md).

### MCP

A common way for AI apps to use other programs as tools. Through it, such an app can drive lumap.

More about it: [MCP](../developers/mcp.md).

### HTTP

The way a web browser asks for a page. A program can use it to ask lumap for something.

Also: HTTPS.

More about it: [The lab](../developers/lab.md).

### JSON

A plain-text way for programs to write down a list of things and their values.

More about it: [The lab](../developers/lab.md).

### token

A long secret word that a program sends to prove that it may ask.

More about it: [The lab](../developers/lab.md).

### Companion SDK

A folder of ready-made code and examples for a programmer who wants to connect something to lumap.

Also: SDK.

More about it: [Companion clients for Python and Node](../developers/companion-clients.md).

### LLM

An AI that reads and writes text, such as Claude.

More about it: [The companion API](../developers/companion.md).
