---
updated: 2026-12-15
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

Each camera's card says what it sees: *Sees all of it*, *Sees part of it*, *Does not see it*,
*Cannot tell* or *Not checked*. **Check it** finds out. Each projector in turn shows a patchwork
of large grey squares that swap for 7 to 10 seconds, and lumap looks for exactly that rhythm and
that arrangement in the camera's picture. A lamp, a television or light thrown back by the room
does not pass for it. Where something is wrong, the card says the one thing to do: turn the
camera left, move it back, close the curtains.

A scan checks the camera by itself first, unless it saw all of it already and has not moved. If
the camera sees nothing, the scan waits: *Check again* once the camera is turned, or *Scan
anyway*. *Scan without the check* skips it once; *Check that the camera sees the wall before a
scan* in Settings turns it off.

An answer counts while the camera stands where it stood. Move it and the card says *Not checked*
after two seconds; put it back and the answer returns. Answers are kept beside the show's scans.

*Looks at* says what a camera is for: *The wall*, *People in the room* or *A desk*. One that
watches people is never told that it misses the wall, and lumap does not scan with it.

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
