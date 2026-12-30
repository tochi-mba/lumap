---
updated: 2026-12-29
related: [action-camera.md, beam-dimming.md, scan.md, ../interactive/audience-view.md]
---
# Several cameras

Add a second camera that sees what the first one cannot.

One camera is all lumap needs. A second one somewhere else sees its **blind spots**: the side of a box, the wall
under a shelf, a glossy door that glares.

**Before you start:** the first camera works ([The camera](camera.md)), and the second is plugged in or on your
network. Give extra cameras a cable when you can.

## Adding a camera

1. In Rig, on the Camera card, press **+ Add camera**.
2. Choose the **Device**. For a camera without a cable, choose **Wi-Fi camera** and type its **Stream URL**. If you do not
   know it, press **Open Wi-Fi / probe setup** and add the camera there instead: see [Wi-Fi cameras](action-camera.md).
   Then press **Cancel camera** here, and aim the new camera as below.
3. Choose its **Purpose**: **Second view** for one that fills blind spots.
4. Type a **Camera name** and press **Save camera**.
5. On its row, press **Look through it** and aim it. **Rotate left**, **Rotate right** and **Mirror** turn its picture.
6. [Scan the room](scan.md) again. An extra camera has no map of the wall until you do.

**You should see:** the camera under "Additional & role cameras", with the word that says how it is, and after the scan
how far it runs behind the projectors.

**If it goes wrong:**

- The row says something is wrong: look the word up in
  [What the camera card says](camera.md#what-the-camera-card-says).
- A Wi-Fi camera has no picture: check that this computer is on the camera's network, then open **Edit / Re-test** on its
  row and press **Re-test stream**. An `ActionCam_...` camera has no such button: do what the line on its row says.
- Two cameras that each make their own Wi-Fi need a Wi-Fi adapter each: see
  [Action cameras over Wi-Fi](action-camera.md#action-cameras-over-wi-fi).
- The card says "Turned since the scan": scan again before that camera can follow anything on the wall.
- The check before going live names a camera that has no picture or is frozen: see
  [The go-live check](../reference/troubleshooting.md#the-go-live-check).

**Remove**, last on the row, takes a camera off the list. Undo brings it back.

## What each camera is for

### Several cameras

| Purpose | What it does |
| --- | --- |
| **Main** | Is the show's camera, in place of the one chosen at the top of the card. There is one: the camera that had the job becomes a **Second view**. Can [turn the light off](beam-dimming.md) once scanned (to the side is better) |
| **Second view** | Joins every scan and fills blind spots and glare. Can [turn the light off](beam-dimming.md) where somebody stands |
| **Audience view** | Joins every scan. Room views are drawn through its picture, so what lies over the room looks straight from where it stands. Can [turn the light off](beam-dimming.md) once scanned |
| **Drawing** | Follows your hands at a desk, for hand paint |
| **Film only** | Has no other job. Like every extra camera it can film the show |

Change it later in the **Role** menu on the camera's row, or right-click the row, choose **Use it for**, then **Use it as** and
the job.

Every extra camera can film each take into a file of its own: tick it on the **Recording** card in Perform. See
[Record the show](../perform/recording.md).

**Looking through them.** Once there is a scan, Design's **View** switcher lists **Whole room**, each extra camera and
each audience seat. You can drag the corners of unlocked surfaces in any of these views. In **Whole room**, places that
only an extra camera sees are hatched.

## Which camera does what

Only a camera with a job runs:

| Job | Camera |
|---|---|
| Lights, shadows, zones, gestures, recordings | The show's camera: the one on the Camera card, or the one with the purpose **Main** |
| Scans | The show's camera, with every **Second view** and **Audience view** beside it |
| Drawing with your hands | The **Drawing** camera, when there is one |
| Whether anybody is in the room | An extra camera that **Looks at** **People in the room**, when there is one |

So drawing at a desk does not blind the wall. Presence never starts an action camera by itself: its one picture is
yours to spend.

## Scanning with several cameras

Nothing changes in what you press. [The Calibration Studio](calibration-studio.md) wakes every camera that joins the scan first and
shows a word for each, such as "ready" or "waking". An action camera waits until you press its button there and say
yes.

An extra camera never spoils a scan. If it does not start, falls behind, freezes or stops, the scan goes on without it.
The scan sheet says under "Participating cameras" which one was left out, and why.

<details>
<summary>How it works</summary>

The projector shows its patterns once, and every camera photographs each of them. Each camera is timed on the white
picture at the start: lumap watches when its picture turns brighter, and that is its lag. Each camera then photographs
a pattern once its own lag, plus a short settle, has passed. It takes the median of several fresh pictures: seven in a
careful scan, three otherwise. The projector moves on only when every camera has the pattern, so the slowest camera
sets the pace. A careful scan is careful for every camera.

Each extra camera's scan is kept in `<show>.scan/<projector>/views/<camera>/`. If you turn or mirror a camera in lumap
afterwards, its scan turns along.

Only a camera with its own map from the scan places a hand, a light or a shadow on the wall. If the main camera is
nudged, frozen, or unplugged during a live show, a scanned backup camera that has been positively confirmed still at
its scan position takes over hand tracking softly:

- The wall pointer fades smoothly from the old place to the new one over **1 second** with no sudden jump.
- The camera pill and phone remote say in plain words: *"Hands now through \<second camera\>: the main one moved."*
  (or *froze*, *is unplugged*, *is not proved*, or *cannot be trusted*).
- Once the main camera is steady again for 2 seconds, **Put it back** returns hands to it softly over 1 second.
  Scanning again lights the wall, so it is offered only outside a live show.
- A camera that guards the projector beam is never stolen for hands if doing so would stop it guarding (D1).
- A second camera moved far (for example 40 px while switched off) or not yet confirmed still is not believed for
  hands. In a room too dim to confirm its scan patches, lumap keeps it held back and says so in words instead of
  guessing.
- A second camera that fails to open or drops is left to rest with doubling pauses (`2 s`, `4 s`, capped at `8 s`)
  even after the hub releases its stream, so lumap does not retry every second. A network camera that rejects its
  password rests for `60 s` to avoid locking the account until you change its credentials or retry. Working backup
  cameras are still chosen immediately, and the handover line is said once per outage.
- If no trustworthy backup camera is available, hands pause and the wall stays dim (D1).

**One clock for all cameras.** Every camera picture is dated to when it was taken, by taking the camera's delay off
the time it arrived. Delays come from the scan, from the check that a camera sees the wall, or from the show itself. A
camera with no known delay may still count people, but never places them on the wall. If a camera sends the same
picture twice, lumap skips it, so that a stuck camera ages out instead of being believed for ever. When several cameras
see the same spot, one that is more than 0.5 s behind the quickest never steers: it only confirms and counts.

**One tracked world for hands and people.** Every proven camera that sees a projector's wall feeds one fused list of
ephemeral tracks (no faces, no pictures kept; each track is only a number for this visit). When one camera loses sight
of a hand (for example when covered or blocked), another proven camera that still sees it keeps the hand cursor and
companion tracking going. lumap scores each camera at the hand's spot using merged scan coverage, hand size in pixels
(hands under 40 px count less), freshness, exposure, and pose proof. If two cameras disagree beyond their combined
error for more than 1 second, lumap never averages them: it keeps the steering camera and reports the gap on the status
line. Left and right handedness are read from each camera's scan map instead of assuming a selfie view, and isolated
mirror patches are flagged. For beam dimming, an unsure (`Guessed` or `Gone`) track never turns dimming off early.

The reasoning behind the design is in [plans/multi-camera.md](../plans/multi-camera.md).

</details>

## Place by light

Let the projector show you where the second camera should look.

**Before you start:** a camera with the purpose **Second view** or **Audience view**, and a scan with the main camera.

1. On the Camera card, press **Place by light**. The projector lights every place that the main camera could not see.
2. Carry the new camera until its picture shows the lit patches. The card says how much of its picture they fill.
3. Press **Done placing**. The patches go off, and a quick check runs with every camera.

**You should see:** a line that says what the new camera adds, such as
*Sees 18% the wall camera cannot. The camera views fit together (1.2 px).* With fewer than 60 shared
projector pixels, it says that there is too little shared wall to compare and prints no
agreement number. If under 60% of shared points fit one room (a planar fit for a flat wall or the
eight-point epipolar fit for a 3D room), the join is refused with *The projector or something large
moved since the first look. Scan again from the first place.* **Cancel placing** stops without a check.

## Walkaround

With one camera you can carry it round the room and photograph the wall from several places. You seldom need this: at
the end of a scan lumap says when [one look was enough](scan.md#one-more-look-only-when-it-helps).

1. On the Camera card, open **Walk around the room (one camera)** and tick **Use walkaround**.
2. Carry the camera a few steps to a new place and aim it at the wall.
3. Press **Test this spot**. The projector lights up for a moment, and lumap says **Good spot - take the photo**, or
   which way to turn or move.
4. Press **Take photo from here**.
5. If lumap offers **Scan from this spot**, press it. The spot then gets a map of its own.
6. Do the same from the next place, as often as you like.

**You should see:** each spot in the list with how much it sees, and on the little room map. The map colours the wall
by how often it was seen: "Wall seen once", "Seen twice" and "Seen 3+ times". The more is seen twice, the better lumap
knows the room's depth.

**Audience seats.** Tick **I watch from here** to keep the last photo's spot as a seat. **View from seat** and
**Spin the view** turn the room map.

**If it goes wrong:**

- "The camera has not moved since the last photo": carry it further.
- A scan from a spot was stopped: press **Scan from this spot** again, or **Remove** beside the spot.
- **Test this spot** does not run: it waits while a show runs and during a blackout.
- The room map stays flat: the line under it says why. Two spots with a map have to stand well apart, and see more than
  one flat wall.

<details>
<summary>How it works</summary>

A spot that matches the room's scan takes its map of the wall. The room scan stays in place. Spots with a map are fused
into one view.

**Test this spot** shows black, white and what is still missing, and looks at three photos: does the camera see the
light, how much of its picture that fills, is it cut off, sharp, too bright, held still, and does it show something the
earlier looks lack. The answer counts for where the camera stood.

Once two spots have a map, or two cameras scanned together, lumap works out where the two cameras stood and draws the
room map with its depth. Depth is to scale with the picture's width and never in metres: a small room seen from close
and a large one from far look the same to a scan.

A saved show keeps its spots with its scans, in `<show>.scan/walkaround/<spot>/` (`white.png`, `black.png`,
`cam2proj.png`, `spot.toml`), and loads them when it opens again.

</details>

## Depth sensors (Kinect)

Two ordinary cameras are enough for blind spots, for turning the light off where somebody stands, and for touching the
wall in lit rooms. For total darkness, live depth preview, wall touch distance, Kinect v1 tilt control, beam dimming,
and Game Mode body OSC, lumap supports plug-and-play Kinect v1 (Xbox 360) and Kinect v2 (Xbox One) sensors on Windows.
See [Depth sensors (Kinect)](camera.md#depth-sensors-kinect) for power, USB 3.0, and SDK requirements.
