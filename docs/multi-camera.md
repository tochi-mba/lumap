# Several cameras

One camera is all lumap needs, and with one camera nothing on this page changes anything.
A second camera somewhere else sees what the first cannot (the side of a box, under a shelf,
through glare on a glossy door). The reasoning behind the design is in
[plans/multi-camera.md](plans/multi-camera.md).

## Adding a camera

Setup's Camera card lists the main camera at the top and every extra camera under it.
*+ Add camera* opens a short sheet: the device (any system camera, or *Action camera (Wi-Fi)*),
its purpose (*Second view*, *Audience view*, *Drawing*, *Film only*) and a name.

Every camera is equal to the main one:

- *Rotate (id) left*, *Rotate (id) right* and *Mirror (id)* turn and flip its own picture, kept
  in the show with the camera (`[[camera.views]]` `view`), so a phone on its side is upright in
  scans, checks and the room view;
- *Look through (id)* shows its live picture, to aim it;
- under it, its lag behind the projectors as the last scan measured it (*Runs 640 ms behind
  the projectors*). The main camera shows its lag the same way.

## Scanning with several cameras

Pre-Flight in the Calibration Studio opens every extra camera and shows a pill for each
(*ready*, *waking*, *frozen*, *problem*, *needs restarting*), so a slow phone is awake before the stripes start.

During the scan every camera photographs every pattern. Each camera is timed on the white
picture at the start: lumap watches when its picture turns brighter, and that is its lag. Each
pattern is then photographed by each camera only once its own lag (plus a short settle) has
passed, from the median of several fresh frames (seven in a careful scan, three otherwise), and
the projector moves on to the next pattern only when every camera has it. A careful scan, asked
for or turned on by the room's light, is careful for every camera.

An extra camera never fails the scan. If it has not started when the stripes begin, never shows
the projector's light, falls behind, freezes or stops, the scan carries on with the cameras
that work and says which one it left out and why (the sheet's *Participating cameras* pills, and
a line on the result).

## Place by light

With a *Second view* or *Audience view* camera and a scanned projector, *Place by light* lights
every projector pixel the main camera could not see in the signal colour. Carry the new camera
until its live picture shows the lit patches (the card says how much of its picture they fill),
then press *Done placing*: the patches go off and a quick check runs with every camera. Its real
result says what the new camera adds (*Sees 18% the wall camera cannot; agrees within 1.2 px*).

## Walkaround

*Use walkaround* (Setup's Camera card) builds a view of the room from one camera carried to
several spots. *Take photo from here* keeps what the camera sees; a photo from where the last
one was taken is refused (*carry it to the next spot first*). A spot that matches the room's
scan takes its map of the wall; a spot somewhere new offers *Scan from this spot*, which scans
from there and gives the spot its own map. The spots with a map are fused into one view (lines
under the card say what each spot adds), and the room map counts for each part of the wall how
many spots saw it.

Once two spots have a map (or two cameras scanned together), lumap works out where the two
cameras stood and draws the room map with its depth: what stands off the wall stands off it. The
line under the map says what is known. It stays flat, with the reason, when both saw one flat
wall only, stood in nearly the same spot, or share too little of the picture. Depth is to scale
with the picture's width and never in metres: a scan measures angles, so a small room seen from
close and a large one from far look the same to it.

A saved show keeps its spots with its scans, in
`<show>.scan/walkaround/<spot>/` (`white.png`, `black.png`, `cam2proj.png`, `spot.toml`), and
loads them when it opens again.

## Action cameras over Wi-Fi

An action camera makes its own Wi-Fi network and answers at `192.168.100.1`. Joining it
changes this computer's connection, so lumap never joins by itself. *Action camera Wi-Fi* (on
the Camera card, and in the Calibration Studio) lists this computer's Wi-Fi adapters and the
action cameras in range, and says which adapter to use:

- with a spare adapter, *Join (network)* joins on it straight away;
- when the only free adapter carries the internet, the first click says in plain words what
  joining cuts off, and nothing is joined until *Yes, join (network)*;
- with one adapter, which also carries the phone remote or a Wi-Fi webcam, no join is offered:
  plug in a second (USB) Wi-Fi adapter, or join by hand.

Joining is never offered while the show is live or a projector window is open. Once joined,
*Add (network) as a camera* adds it as an extra camera. Two action cameras need two adapters,
because both answer at the same address; lumap reaches each through the adapter whose address
its camera was added with (`adapter` in the show file). An adapter that is on the camera's network already
(joined in Windows, say) is shown as *joined*, with the same *Add (network) as a camera*, and
what is out of reach meanwhile.

### What this camera is like

lumap speaks to the camera as it was measured (`ActionCam_*`, firmware 20240708 V1.3), and
three of its habits are worth knowing before a show depends on it:

- **One picture each time it is switched on.** The camera's card says so before the first
  *Look through (id)*, while you can still decide. The camera gives its live picture to the first
  connection that asks after it starts, and to no other. lumap opens it once, shares it between
  everything that watches (the card, a scan, a recording) and never closes it, not even when
  nothing watches. If the picture does end (the camera's Wi-Fi was left, lumap was closed, the
  camera hung up), the card shows *needs restarting* and says what to do: take the camera's battery out, put it back, switch it on
  and join its Wi-Fi again. Until then its own buttons stay stuck too. lumap does not keep
  asking a camera in that state; it asks again by itself once the camera has been away and
  come back.
- **Its Wi-Fi goes to sleep.** With nobody using it the camera switches its network off within
  about a minute, and Windows goes back to your own. Press the camera's Wi-Fi button and join
  again. While lumap shows its picture the network stays up.
- **640x360, about 12 pictures a second**, with the date burnt into the corner.

The camera sets its own exposure from the whole picture, so a bright projection in a dark room
comes out burnt white. *Exposure of (id)* on its card asks it to film up to two stops darker or
brighter; *As the camera has it* asks nothing. It is asked while its picture runs and the card
then shows what the camera says it uses. This has not been tried on a real camera yet: look
through it to see whether the live picture changes.

Windows goes back to a network it joins automatically whenever it likes, which ends the picture:
turn off *Connect automatically* for your own network while you use the camera.

*Pull 1080p SD card clip from (camera)*, on the **Recording** card in Perform, copies the newest clip off the
camera's own card beside the last take and lines it up by the sync flash. Reading the card ends
the live picture, which then needs the battery out and in, so pull it when you are done filming.
This has only been tested against a stand-in for the camera, not a real one.

When the camera does not start, the card says why under *Look through (id)*: *out of reach*
when this computer is not on its Wi-Fi or the camera has switched that off, held by another app
(it answers one at a time: close the camera's own phone app), or which step it refused.
