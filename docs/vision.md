# Camera vision

What lumap does with the camera after the room scan: checks, picking surfaces, hands, zones,
extra cameras, finding a controller, and where the pictures go.

The scan itself (aiming, daylight, phones, the close-up checks, alignment, *Whole room*, room
views) is in [the manual's camera section](manual.md#8-the-camera). This page does not repeat it.

## The Calibration Studio

**What it is.** One window for scanning and for the checks you run after a scan. It has two
tabs: *Quick Scan* and *Check & fine-tune*.

**Where.** Rig, the *Camera* card: *Check & fine-tune...* beside *Scan the room*, or
right-click the card and choose *Open the Calibration Studio*. Before any projector is scanned it
opens on *Quick Scan*; after, on the checklist.

*Quick Scan* starts with *Step 0 · Pre-Flight Check*: the camera's state (*camera ready*,
*waking camera*, *attention*) and how many projectors are placed on a display. When the camera
has a problem the panel says which (*No camera detected*, *Camera feed is frozen*, *Camera is
busy in another app*, *Phone or Wi-Fi camera looks offline*, *Camera could not start*) and offers
*Retry camera*, a camera switch, and *Manual 4-corner pin* to skip the camera and drag corners by
hand. *Start Quick Scan* runs the same scan as *Scan the room*.

*Check & fine-tune* needs a scan (without one it says *No room scan yet* and offers *Go to Quick
Scan*). With several scanned projectors, pick one under *Projector:*. Each check takes seconds
and changes nothing until you accept its result:

- *Check projector drift*: a two-second check that each projector is still where it was
  scanned. Use it when the picture slid off its surfaces.
- *Check alignment of all surfaces*: projects every outline and measures each side against the
  real edge. The sheet is described under "Check the alignment" in the manual.
- *Check position*: shows white and black on the chosen projector to confirm it is where the
  scan says.
- *Check glare*: photographs the wall dark and with the show, and lists bright spots and light
  landing outside your surfaces, each with the surface it is on. *Dim* lowers that surface's
  level by a quarter (never below 10 %); *Mask* cuts the spot out of the surface (or of every
  surface on that projector when the spot is on none). Both are one undo step. A clean result
  reads *Glare check clean on* the projector, with its peak and stray light.
- *Sharpen unsure spots*: the close-up pass over the places the scan read badly.

Under the checklist, *See them in Design* goes to Design with the found surfaces, *Show it on the
wall* replays the reveal, and *Close* closes the window.

**What can go wrong.** The checks use the projector windows and the camera: with the camera
held off (*Camera busy* on the card) or no picture, they cannot run. Glare results name the kind
of spot in a technical form (for example `glare_hotspot`); the surface name and the peak are
what matter.

## Picking surfaces from the scan

All of these are in Map, the toolbar's *Tools* menu, and need a scan of the projector you are on.

**Find surfaces.** The scan looks for flat areas in the room. *Find surfaces* (with the count in
brackets) shows them as dashed outlines, and a strip in the canvas corner says how many areas
were found. Click one for *Combine all into one*, *Use only this*, *Keep all ... separate* or
*Cancel*; the strip itself has *Combine into one surface*, *Add as separate surfaces* and
*Hide*. *Keep light off depth edges* (on by default) pulls in the sides that run along a step
back in the room, so light meant for an object does not spill onto the wall behind it.
*Found surfaces* in *Overlays* shows the same outlines.

**Pick Surface.** Click any object in the wall photo and lumap outlines the patch of similar
colour around the click. *Tolerance* sets how alike the colours must be; *Edge trim* pulls the
outline in or pushes it out by a few pixels. Then *Make a surface*, or, with a surface selected,
*Cut it out of* that surface (light stays off the object). *Done* or Esc leaves the tool.

**Pin a point** and **Balance levels** are in the same menu: a pin marks a spot of the real
wall (a light switch, a frame corner) on the selected surface and gives it a name, so content can
be aimed at it; *Balance levels* brings pale surfaces down so they do not glare
beside dark ones, from how much light each sent back in the scan.

**What can go wrong.** Pick Surface works on colour, not depth: a white box on a white wall
leaks into the wall. Lower *Tolerance*, click nearer the middle of the object, or draw the
surface by hand. Find surfaces finds flat areas only; a bowl or a curtain will not appear.

## Hands

Hands are followed by two small models from Google MediaPipe (a palm detector and a hand
landmark model, Apache-2.0), in the ONNX versions published by OpenCV Zoo. The installer puts
them in a `models` folder beside `lumap.exe`; `installer/fetch-models.ps1` downloads them, each
pinned to one revision and checked against a SHA-256. lumap runs them itself, on this computer;
the `LUMAP_MODELS` environment variable points at another folder.

**Paint with your hand** (Content, the *Room FX* group of the library). Pinch thumb and finger to
draw, open your hand to stop, make a fist to clear. Its panel has *Draw at this computer*: choose
a *Drawing webcam* (a webcam on the desk, facing you) and draw in its mirrored preview. The scan
stays calibrated to the wall camera; with a separate drawing webcam its whole picture stands for
the projector's whole picture. *Clear the paint* wipes it.

**Grab corners with a pinch.** In Map, on the projector's own picture (*View* ▸ *Projector*),
turn on *Edit on the wall*; once the projector has a scan, *Hands* appears beside it. Pinch near a corner on the real wall to grab it, move, and open your
hand to let go: one undo step per grab. It moves the corners of four-corner surfaces only.

**What can go wrong.** If the models are missing, or the build has no hand tracking, the paint
panel says *Hands cannot be followed here* and why (which model is missing from which folder),
and *Paint with light* still works. Hands are tracked in the camera's picture, so a hand the
camera cannot see clearly (backlit, far away, half out of frame) is not followed.

## Zones and gestures

**Where.** Perform, the **Control** tab, the *Camera* card. *Add a zone*, or drag across the camera picture.
Each zone has a meter and a *Sensitivity* value; *Delete zone* removes it. While a hand is seen,
*Gestures* lists what it is doing: Pinch, Open hand, Fist, Swipe left, Swipe right, Thumbs up,
Point.

**Tie one to something.** Under *Camera learn*, pick a *Target* or type an *Address* (such as
`/cue/go`), press *Learn as fader*, *Learn as button* or *Learn as switch*, then move in a zone or
make a gesture. *Cancel camera learn* stops waiting. Any parameter's right-click menu has *Camera
Learn (zone / gesture)* for the same thing. Each mapping is listed with *Forget*.

**What can go wrong.** Zones need only the camera; gestures need the hand models above. A zone
that fires too easily wants a lower *Sensitivity*, one that never fires a higher one. A zone or
gesture that is mapped, or that an automation waits for, keeps the camera running, in show mode
too. When the camera stops, freezes or falls silent for about a second and a half more than its
usual delay, whatever a hand or a zone held is let go: a held blackout ends, a fader goes to its
low end, a brush lifts and a grabbed corner is dropped.

## Several cameras

**Where.** Rig, the *Camera* card, *+ Add camera*. Pick the *Device*, its *Purpose*, a *Camera
name*, then *Save camera* (or *Cancel camera*). Extra cameras are listed under *Additional & role
cameras*, each with its state (*on*, *starting*, *frozen*, *problem*, *out of reach*,
*needs restarting*, *idle*), a *Rename* button, a *Role for* menu and a *Remove* button (each followed by the camera's name or id). Right-click a row for *Use it for* (*Use it as* each role), *Rename this
camera* and *Remove this camera* (undo brings it back).

What each role does today:

- *Main*: becomes the show's camera in place of the one chosen at the top of the card.
- *Second view* and *Audience view*: join every scan. The projector shows its patterns once and
  every such camera is photographed with the main one; the scan sheet lists them under
  *Participating cameras:*. Each one's scan is kept in `<show>.scan/<projector>/views/<camera>/`.
- *Audience view* also changes room views: a projector whose scan includes an Audience view camera
  draws room views through that camera's picture, so content laid over the room looks straight
  from where that camera stands. Lay the content out in that camera's picture, not the main
  one's.
- *Drawing* and *Film only* are kept with the show, but nothing uses them yet: hand paint uses the
  *Drawing webcam* in its own panel, and recording films through the main camera.

**Looking through them.** In Map, the toolbar's *View* switcher lists, once a scan exists,
*Whole room*, then *Camera:* and each extra camera, then *Audience:* and each audience seat.
Corners of unlocked surfaces can be dragged in any of these views; lumap carries the move back to
the projector. In *Whole room*, places that only an extra camera sees are hatched.

**Audience seats.** Under the card, *Walk around the room (one camera)* with *Use walkaround*
lets one camera photograph the wall from several places (*Test this spot*, *Take photo from
here*). Tick *I watch from here* to keep the last photo's spot as a seat; *View from seat* and *Spin the
view* turn the little room map. Seats are what the *Audience:* entries are.

**What can go wrong.** Each extra camera is photographed at the moment the main camera is, with
no wait of its own: a camera that runs well behind the main one (a phone over Wi-Fi) reads
poorly. Give extra cameras a cable, or keep the slowest camera as Main. An extra camera added
after a scan has no scan until you scan again. With more than one camera, the check before going
live names any camera that has no picture or is frozen (*Camera trouble:*). The walkaround photos are kept only while lumap
is open.

## Locate controller

**What it is.** lumap finds a DualShock controller in the room by its light: the lightbar goes
dark, then white, for about a second while the camera watches. Games and the Light Bridge use
where it sits. See [Several controllers, roles and haptic clips](controllers.md).

**Where.** *Locate controller* on the camera card, the scan results, the controller card and the
Light Bridge, with a pill saying *Located*, *Not located yet* or *Controller off*, and *Cancel
locate* while it runs. *Also locate controller light* on the camera card and in *Quick Scan* does
it right after a scan.

**What can go wrong.** The button is greyed out until the controller is on. *Could not spot
controller lightbar* means the camera did not see the light: turn the lightbar toward the camera,
and if DS4Windows keeps it locked blue, set its Lightbar Mode to Passthru. It also stops when no
camera is set up or the camera gives no picture.

## Focus, optics and room features

*Focus map*, *Simulate room optics*, *Unreached shadows* and *Room features* are in Map's
*Overlays* menu and are described in the manual ("See the focus & room realism"). The scan
results sheet has the same layers as toggles (*Relief*, *Focus blur*, *Unreached shadows*,
*Troubles*, *Room features*). Room features also have their own list in Design's **Library**,
with *Put light here* to frame a ledge; see [Room effects that read the scan](room-effects.md)
for what the room effects do with them.

## Where the pictures go

Camera pictures, scans and recordings stay on this computer: scans in `<show>.scan/`, takes in
`recordings` beside the show file. The camera only runs while something uses it. Three things can send a picture
further, and each is off until you turn it on:

- **The Co-Pilot.** It sends a room photo to Claude only with *Allow sending room photos to
  Claude* ticked (Settings, or the Co-Pilot panel, which says *Room photos are withheld until you
  grant consent below* while it is off). A step that needs a photo asks first, with *Allow photos
  & approve*.
- **The AI Companion.** It sees the simulated wall, not the camera, unless *Allow AI to access
  live camera* is ticked (or the *Open room* privacy tier is chosen). See
  [the AI Companion](companion.md).
- **The lab.** `lumap --lab` serves camera photos to programs on this computer only; see
  [the lab](lab.md).
