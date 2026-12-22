---
updated: 2026-12-22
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
*+ Add camera* opens a short sheet: the device (any system camera, or *Wi-Fi camera* with an inline *Stream URL*, *Protocol*, and *Open Wi-Fi / probe setup* shortcut),
its purpose (*Main*, *Second view*, *Audience view*, *Drawing*, *Film only*) and a name. On a *Wi-Fi camera* row, lumap shows its live protocol and resolution badge, redacted URL, and *Edit / Re-test* controls. *Re-test stream* runs in the background and shows
*Testing...* until it ends (a few seconds; looking up the Wi-Fi adapter's address is stopped
after five), and it does not start a second test while one runs.

Every camera is equal to the main one:

- *Rotate left*, *Rotate right* and *Mirror* turn and flip its own picture, kept
  in the show with the camera (`[[camera.views]]` `view`), so a phone on its side is upright in
  scans, checks and the room view (even an existing extra camera scan map reorients automatically);
- *Look through it* shows its live picture, to aim it, and turns into *Stop looking*. When the
  camera stops, its last picture stays, dimmed, with its age over it (*Last picture, 2 min ago*);
- under it, its lag behind the projectors as the last scan measured it (*Runs 640 ms behind
  the projectors*). The main camera shows its lag the same way.

## Scanning with several cameras

The Calibration Studio opens every extra camera and shows a pill for each
(*ready*, *waking*, or what is wrong, such as *frozen* or *not connected*), so a slow phone is awake
before the stripes start. An action camera is not asked until you press its button there and say yes.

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

## Which camera does what

Each job goes to one camera, and only a camera with a job runs:

| Job | Camera |
|---|---|
| Scans, lights, shadows, zones, gestures, recordings | the show's camera: the one on the Camera card, or the one with the purpose *Main* |
| Drawing with your hands | the *Drawing* camera, when there is one |
| Whether anybody is in the room | an extra camera that *Looks at* *People in the room*, when there is one |

So drawing at a desk does not blind the wall. Zones are drawn on the show's camera and stay
with it. Presence never starts an action camera by itself: its one picture is yours to spend.

## When the main camera is lost

In a live show that follows hands, lumap notices within about a second that the main camera was
knocked or unplugged. A picture that froze takes a few seconds to notice, and a covered lens about
ten. A second camera then follows your hand for it, when:

- its purpose is *Second view*, and it *Looks at* the wall;
- it took part in the scan, has not been moved since, and a check has not said that it does not see
  the projector's light.

It places hands only on the projectors it was scanned with. Of several, the one that knows the most
projectors is taken, and one that does *Beam dimming* only when there is no other as good. It goes
on dimming all the same. A camera that is off is started for this, and the pointer is gone until it
has started; an action camera is never started by itself.

The pointer waits where it was for up to a second, then glides to where the second camera sees your
hand, so what you hold does not jump. The status line says it: *Hands now through Sofa: the main one
moved.* Put the main camera back and hands go back to it once it has been good for two seconds.

Only the pointer goes over, with what it holds and the menus it opens on the wall. Hand paint,
signs, zones, lights, shadows and games stay with the main camera and wait for it.

## Place by light

With a *Second view* or *Audience view* camera and a scanned projector, *Place by light* lights
every projector pixel the main camera could not see in the signal colour. Carry the new camera
until its live picture shows the lit patches (the card says how much of its picture they fill),
then press *Done placing*: the patches go off and a quick check runs with every camera. Its real
result says what the new camera adds (*Sees 18% the wall camera cannot; agrees within 1.2 px*).

## Walkaround

At the end of a scan lumap says when one look was enough (see
[Scan the room](scan.md#one-more-look-only-when-it-helps)). *Use walkaround* (Rig's
Camera card) is there when you want to add extra views by hand from around the room, with
no fixed count of three. *Take photo from here* keeps what the camera sees; a photo from where the
last one was taken is refused (*carry it to the next spot first*). A spot that matches the room's
scan takes its map of the wall; a spot somewhere new offers *Scan from this spot*, which scans
from there and gives the spot its own map. The room scan stays in place. You can retry a stopped
scan with *Scan from this spot* or choose *Remove* beside a spot to forget its photo and map. The
spots with a map are fused into one view (lines under the card say what each spot adds), and the
room map counts for each part of the wall how many spots saw it.

Once two spots have a map (or two cameras scanned together), lumap works out where the two
cameras stood and draws the room map with its depth: what stands off the wall stands off it. The
line under the map says what is known. It stays flat, with the reason, when both saw one flat
wall only, stood in nearly the same spot, or share too little of the picture. Depth is to scale
with the picture's width and never in metres: a small room seen from close and a large one from
far look the same to a scan.

*Test this spot* measures before you take the photo whether it is worth it. The projector shows
black, white and what is still missing, and lumap looks at three photos: does the camera see the
light, how much of its picture that fills, is it cut off, sharp, too bright, held still, and does it
show something the earlier looks lack. Only then it says *Good spot - take the photo*; otherwise it
says what is wrong and which way to turn or move. The answer counts for where the camera stood: test
again after moving it. *Stop the test* ends it and saves nothing, and it does not run during a show
or a blackout. The room map uses colours: the wall seen from one
spot (*Wall seen once*), from two (*Seen twice*) and from more (*Seen 3+ times*). *Your seat* marks
where you watch from. The more of the wall is seen twice, the better lumap knows its depth.

A saved show keeps its spots with its scans, in
`<show>.scan/walkaround/<spot>/` (`white.png`, `black.png`, `cam2proj.png`, `spot.toml`), and
loads them when it opens again.

## What each camera is for

### Several cameras

**Where.** Rig, the *Camera* card, *+ Add camera*. Pick the *Device*, its *Purpose*, a *Camera
name*, then *Save camera* (or *Cancel camera*). Extra cameras are listed under *Additional & role
cameras*, each with its state (such as *on*, *starting*, *idle*, *paused*, *used by another app* or
*not connected*; the sentence under a camera in trouble says what to do), a *Rename* button, a *Role*
menu and, last, *Remove* (undo brings the camera back). Right-click a row for *Use it for* (*Use it as* each role), *Rename this
camera* and *Remove this camera* (undo brings it back).

What each role does today:

- *Main*: becomes the show's camera in place of the one chosen at the top of the card.
- Only a camera with its own map from the scan places a hand, a light or a shadow on the wall. If
  you turn or mirror an extra camera afterwards, its saved scan views reorient with it automatically;
  if the main camera is lost during a live show, a scanned *Second view* camera follows your hand in
  its place (see [When the main camera is lost](#when-the-main-camera-is-lost)).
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

**What can go wrong.** A camera that runs far behind the main one (such as a phone over Wi-Fi)
slows the scan down while the scan waits for it to catch up: give extra cameras a cable when you
can. An extra camera added after a scan has no scan until you scan again. With more than one
camera, the check before going live names any camera that has no picture or is frozen (*Camera
trouble:*).

**One clock for all cameras.** Every distinct camera picture is dated to when it was taken
(`arrived - delay`), along with a timing spread equal to half a frame interval plus measured
arrival unevenness. Delays come from the scan, the sighting proof, or live projector expectation
matching; a camera with no known delay may still count people, never place them on the wall. If a
camera sends the exact same picture twice, lumap skips analysing it and leaves its timestamps
unchanged so a stuck camera ages out instead of being believed forever. When multiple cameras see
the same spot, a camera more than 0.5 s behind the quickest one never steers; it confirms, counts,
and keeps the track number alive, while drawn positions glide over 0.15 s and pointing stays sharp
(carried forward for at most 0.4 s).

## Two cameras vs an active depth sensor

Standard RGB cameras remain the first-class default: one webcam handles scans, zones, and hands,
and adding a second RGB camera unlocks blind-spot coverage, eye-safe beam dimming, and two-view
triangulated wall touch.

A depth sensor for rooms run in near-total darkness, such as a Kinect, is planned; lumap does not
take a depth feed yet.
