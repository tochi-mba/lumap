---
updated: 2026-12-20
related: [phone-camera.md, scan.md, several-cameras.md]
---
# The camera

Choose a camera, turn its picture the right way up, and know where its pictures go.

A webcam that sees the whole wall lets lumap scan the room, find surfaces and react to people.
A laptop's own camera sitting on the projector works; a USB webcam on a tripod sees more of the
room's shape. On Windows, allow desktop apps to use the camera (Settings ▸ Privacy ▸ Camera).
The camera only runs while something uses it: its picture where you can see it, a scan, room
content, or a zone or gesture that drives something. It starts in the background, so a phone
that takes seconds to answer does not hold up the editor or the projectors; until its picture
arrives the place for it says *Starting the camera*. The cameras are looked for in the
background too: a camera card says *Looking for cameras* until the list arrives, and *Refresh*
keeps the list it has until the new one is in. Pictures stay on the computer, except a photo
you allow the Co-Pilot to send to Claude and, with *Allow AI to access live camera* on, the
companion's view (see [Where the pictures go](#where-the-pictures-go)).

## Does it see the wall?

Each camera's card says whether it sees the projectors' light, and **Check now** finds out. A scan
checks by itself first. See [Check that a camera sees the wall](camera-check.md).

## Keep it open, or lend it

A camera that closes between jobs can be slow to start again, above all a phone. Two boxes on the
**Camera** card change that:

- *Keep the camera open* holds it open between scans and photos, for up to 30 minutes. The card and
  a note in the corner say how long is left. *Let it go* ends it sooner.
- *Camera busy* gives the camera to another app while the projectors carry on. Untick it, or press
  *Release* on the note in the corner, to take it back.

Right-click the card for the same two, there called *Hold it open* and *Mark it busy for another
app* (then *Release it back to lumap*). When no camera shows up at all, plug it in and press *Look for
cameras again*.

## A camera on its side

A phone mounted in portrait sends the room on its side, often
between black bars. On the **Camera** card in Rig, *Rotate left* and *Rotate right* turn its picture
a quarter at a time and *Mirror* flips it; each turn also finds the black bars and cuts them off
(when the picture is too dark to tell, the bars stay as they were). The card says how the
picture is set (*turned 90 degrees, black bars cut*). Once a projector is scanned, lumap knows
which way its top is in the camera's picture: when that is not the picture's top, the card
offers *Rotate to match the projector*. The turn is kept in the show (`[camera.view]`: `turn`,
`mirror`, `crop`) and applied the moment camera pictures come into lumap, so the Camera step,
the room view, scans, checks, lab photos and recordings all see the room upright. A scan is
made in the upright picture, so turning the camera puts the scans taken the other way out of
use (the card says *scan again*); they stay on disk, and turning back brings them back.

## More cameras

*+ Add camera* adds a second camera (a system camera or a Wi-Fi action
camera). Each extra camera has its own *Rotate*, *Mirror*, live picture and lag, joins every
scan paced by its own lag, and is left out (with the reason said) if it fails, freezes or drops
out; one camera works exactly as before. See [Several cameras](several-cameras.md).

Each camera has a purpose, and the app says in a few words what it is:

| Purpose | In the app's words |
|---|---|
| *Main* | *Main room view (canvas, map, checks)* |
| *Second view* | *Fill blind spots & glare during scans* |
| *Audience view* | *Preview how the room looks from a seat* |
| *Drawing* | *Hand tracking & desk paint* |
| *Film only* | *Record another angle of the show* |

[Which camera does what](several-cameras.md#which-camera-does-what) says which jobs each one gets.

## Shadows from a camera that runs late

A phone camera often shows the room a second or more after it happened. lumap judges each
picture against what the projector showed when that picture was taken, so a moving show does
not read as somebody's shadow, even with a camera 1.5 seconds late. An effect that takes a
person's shadow waits until it has kept its shape for about a second: stand still a moment
longer than the camera lags, and somebody walking past is never taken.

## When the camera is on

While lumap uses a camera the top bar says *Camera on* (or *2 cameras on*), in every workspace and
over a live show. Click it for what the camera is used for now, whether a film is being made, and
what may be sent on. *Turn the camera off* makes everything let go of every camera, also the ones
shown as content on the wall, which goes black; a film under way ends. The cameras stay off until
*Turn the camera on again*. *Show a small dot on the wall while it is on* puts a dot in the corner
of every projector, for guests. An action camera keeps sending, because it would not start again,
but nothing looks at its picture.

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
  [the AI Companion](../developers/companion.md).
- **The lab.** `lumap --lab` serves camera photos to programs on this computer only; see
  [the lab](../developers/lab.md).

## Standard webcam vs optional dark-room depth sensors

Standard RGB webcams (Tier 1) are the default and need no extra drivers, adapters, or sidecars on
Windows, macOS, or Linux.

For pitch-black rooms where RGB webcams cannot see people or wall touches, lumap also accepts an
optional local depth and body feed (Tier 2) such as the Windows Kinect sidecar
(`lumap-kinect-bridge.exe` placed beside `lumap.exe`):

| Sensor | Resolution & streams | Tracking & power trade-offs |
|---|---|---|
| Standard webcam (Tier 1 default) | RGB video (640x480 to 1080p) | Zero extra software; needs room or projector light to see people and shadows. |
| Kinect v1 (Xbox 360 / Microsoft 1414) | 640x480 depth + player-index mask + IR (SDK v1.8) | 2 full skeletons + up to 6 player positions; runs over USB 2.0 + external 12V adapter; slightly wider minimum range and softer edges than v2. |
| Kinect v2 (Xbox One / Windows v2) | 512x424 active ToF depth + IR + `BodyIndexFrame` (SDK v2.0) | 6 full skeletons + `FaceFrame` head pose; sharper dark-room edges and 1-3 cm wall tap accuracy; requires a dedicated USB 3.0 controller + Xbox One PC USB 3.0 Adapter (or 12V mod). |

If the external depth sensor is unplugged or the sidecar stops for 1.5 seconds, lumap falls back
automatically to standard webcam tracking without interrupting a live show.

## Use my phone

Under **Rig -> Camera**, click **Use my phone** for a step-by-step Android & iPhone webcam guide (for apps such as Camo, Iriun, or DroidCam) alongside an automatic **Check for phone camera** arrival watcher. When your phone appears as a new video device, click **Use this phone camera** once to select it and start scanning right away.
