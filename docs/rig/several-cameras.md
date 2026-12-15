---
updated: 2026-12-15
related: [action-camera.md, beam-dimming.md, scan.md, ../interactive/audience-view.md]
---
# Several cameras

Add a second camera that sees what the first one cannot.

One camera is all lumap needs, and with one camera nothing on this page changes anything.
A second camera somewhere else sees what the first cannot: its **blind spots**, where something stands
in front of the wall (the side of a box, under a shelf) or a glossy door glares. The reasoning behind the design is in
[plans/multi-camera.md](../plans/multi-camera.md).

## Adding a camera

Rig's Camera card lists the main camera at the top and every extra camera under it.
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

*Use walkaround* (Rig's Camera card) builds a view of the room from one camera carried to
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
with the picture's width and never in metres: a small room seen from close and a large one from
far look the same to a scan.

*Test this spot* says before you take the photo whether it is worth it: *Good spot - take the photo*,
or *Not great here - see below* with the reason. The room map uses colours: the wall seen from one
spot (*Wall seen once*), from two (*Seen twice*) and from more (*Seen 3+ times*). *Your seat* marks
where you watch from. The more of the wall is seen twice, the better lumap knows its depth.

A saved show keeps its spots with its scans, in
`<show>.scan/walkaround/<spot>/` (`white.png`, `black.png`, `cam2proj.png`, `spot.toml`), and
loads them when it opens again.

## What each camera is for

### Several cameras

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

**Looking through them.** In Design, the toolbar's *View* switcher lists, once a scan exists,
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
live names any camera that has no picture or is frozen (*Camera trouble:*).
