# Plan: several cameras, several viewpoints

Status: partly built (checked against the code 2026-12-14). Built: camera roles and the
`views` field, Main by role, the moved check and the drawing camera using the right camera,
per-view scans in `<projector>/views/<id>/` with Second view and Audience view joining the scan,
the *View* switcher (*Whole room*, each camera, each audience seat), room views seen from the
audience camera, `/lab/cameras.json` and `?camera=`. In code but not wired to anything yet: the
merge of views, the action camera, telling camera moves from projector moves, recording through
several cameras, touch. Not built: cutting several angles to music, a status dot per camera,
per-camera lab scan images. What a user can do today is in [Camera vision](../rig/several-cameras.md); the
remaining work is on the to-do list (`overhaul-p4-actioncam-multicam-sync`,
`overhaul-p4-wire-multicam-moved-follow`, `overhaul-p7-multicam-record-card-pull`). The rest of
this file is the reasoning behind the design.

## Why

One camera sees the room from one place, so:

- what it cannot see stays unmapped: the side of the box, under the shelf, behind the table
  edge;
- glare it cannot read (a glossy door, the bowl) is a hole in the scan;
- the light that bounces in corners decodes as if it were direct, and nothing can tell;
- "the projector moved" and "the camera moved" are told apart by heuristics (the daylight
  false alarm was one);
- the film of a show has one angle, from wherever the scanning camera had to stand.

A second camera somewhere else fixes each of these. It also makes things possible that one
camera cannot do at all (see "What only two cameras can do").

## The idea that makes it cheap: the projector is the shared ruler

Every camera that sees a projector's patterns during a scan decodes, for each of its own
pixels, which projector pixel lit it. So camera A pixel → projector pixel → camera B pixel
comes straight out of the scan, with no lens calibration, no checkerboard and no 3D. Two
consequences:

1. **One scan feeds every camera at once.** The projector shows each Gray-code pattern once,
   and every camera photographs it. A second camera adds no projector time, only the wait for
   the slowest camera.
2. **Projector space is where views merge.** Per projector pixel we know which cameras saw
   it, how confidently and how sharply. Merging there needs no shared camera picture.

The main camera's picture stays the one room picture: the whole-room canvas, the Map step
and recording crops keep working unchanged. Other cameras add to the scans in projector space
and can be looked through, but nothing is ever stitched into one panorama.

## Roles

Each camera has one role, which is shown on its row and decides what it is used for:

| Role | What it does | Typical camera |
|---|---|---|
| **Main** | the room picture: canvas, Map step, crops, every check | the phone or webcam facing the wall |
| **Second view** | joins every scan; fills what Main cannot see or read | a camera at the side, low or high |
| **Audience view** | where people stand: "as seen from here" pictures, the preview | an action camera at the sofa |
| **Drawing** | hands and paint (today's `draw_device`) | the desk webcam |
| **Film only** | records an angle of the show, used for nothing else | an action camera on a shelf |

Second view and Audience view both join scans. Any camera can also be a live content source,
as cameras already are (`SourceKind::Camera`).

## What two cameras make better

- **Blind spots filled.** A projector pixel Main cannot see but Second view can is mapped. It
  gets content and is no longer an "unreached area" (task `unreached-areas`). The Map step
  says "seen only from the side camera" there.
- **Glare read through.** A specular highlight moves with the viewpoint. Where Main is
  clipped or washed out (`trouble.rs`), the other view usually is not, so troubles count only
  where every camera fails.
- **Bounced light rejected.** Direct light lands on the same projector pixel whichever camera
  looks; light bounced in a corner decodes differently from each viewpoint. Where two views
  disagree beyond a pixel or two, the pixel is marked unsure, not mapped wrong. One camera
  cannot do this, and it is the classic structured-light error in room corners.
- **Sharpness where it matters.** Focus per surface (`scan/surface.rs`) takes the sharpest
  view, and a close-up camera reads fine edges for outline snapping.
- **Moves told apart for certain.**
  - The projection shifts the same way in both cameras: the projector moved.
  - It shifts in one camera only: that camera moved; rescan only that camera.
  - Nothing shifts but the light changed: daylight.

  This replaces guesswork in `moved.rs` and `placed.rs`.

## What only two cameras can do

1. **"Looks right from here."** Put the Audience camera where people sit and scan. Content
   drawn in the Audience camera's picture and sent to each projector through that camera's
   map looks perfectly straight from that one spot, across walls, corners and the box: an
   anamorphic illusion, such as a hole in the floor, a cube floating out of a corner, or a
   word spanning three surfaces. This is the whole-room canvas (task `whole-room-canvas`, PR
   #30) built from a different camera, so it costs almost nothing once that lands. The
   preview shows the room as the audience will see it, which Main, placed for scanning, never
   does.
2. **A film with angles, cut to the music.** Every camera records. The show's score already
   knows the bars and loud passages (`autoshow`), so the takes cut between angles on the beat
   into one finished film: `<show> - take 01 - cut.mp4`, beside each angle's own file. All
   projectors flash a short code at the start of each take so the angles line up, and the
   code survives cameras with no clock (the action camera).
3. **Depth for real.** Main, Second view and the projector form a stereo rig whose geometry
   can be solved from the scan correspondences alone. That gives a 3D point per mapped pixel:
   true depth steps (task `sharper-depth-steps`), the size of the room, light that wraps
   around the box, a water level that fills the room, shadows cast by virtual lights. This
   comes last; the features above need none of it.
4. **Touch.** With two views of a hand, its distance from a surface is known. Touching the
   box can start a cue; hovering does not. One camera sees only that the hand is in front.
5. **People in the beam.** A camera at the side sees a person standing between a projector
   and the wall, which Main, behind the projector, cannot tell from the picture. The projector
   then dims or blacks the light on them, which is kind to eyes and hides the shadow.

## The action camera (Sightline's cameras)

`../sightline` drives the cheap Generalplus Wi-Fi action cameras (Wi-Fi name `ActionCam_*`).
What matters for lumap:

- **Connection.**
  - The camera is its own Wi-Fi network at the fixed address 192.168.100.1. Video is RTSP on
    8080 with RTP/JPEG over UDP. Control is "GPSOCKET" on TCP 8081, which must stay open or
    the camera stops.
  - Only one client at a time, so the Sightline app and lumap cannot both hold it.
  - The protocol is small and documented in Sightline's `docs/PROTOCOL.md`. The reference
    code is `RtspClient.cs`, `RtpJpegReassembler.cs` and `CameraSession.cs` on its `main`.
    Lumap ports it to Rust (task `multicam-actioncam-backend`) rather than depending on
    .NET, and reuses Sightline's captured packets in `protocol/golden/` as test fixtures.
- **Wi-Fi costs an adapter.** Joining the camera's network takes a Wi-Fi adapter away from
  whatever it was on. On the rig, the phone camera is on Wi-Fi, so joining the action camera
  on the same adapter kills Main. Lumap must check before it joins and say so. Two action
  cameras need two adapters, because both are 192.168.100.1. Each socket binds to its
  adapter's own address, as Sightline does. Joining is platform code, so it goes behind
  `live_input` through `netsh wlan` (no unsafe code), with "join it in Windows yourself" as
  the fallback.
- **The picture is small and slow.** The live picture is 640×360 at about 12 fps, JPEG only,
  with latency nobody has measured. Each camera's lag is measured at connect: the projectors
  step from black to white, and lumap times when the camera sees it. The scan paces each
  camera by its own lag, and for the finest stripes waits only on cameras that can resolve
  them (the per-pixel resolvable width is already in `focus.rs`). A 640×360 view is a good
  Second view or Audience view and a poor Main.
- **Wide lens, bent lines.** Homography-based features (surface outlines, `shift.rs`, wall
  fits) assume straight lines. The camera's lens bend is found from its scan of a flat wall:
  the projector's straight rows must come out straight. This needs no checkerboard (task
  `multicam-lens-from-scan`). The per-pixel maps themselves need no correction.
- **No clock, no battery figure.** The camera's clock resets to 2024 when it loses power, so
  sync comes from the flash code. Battery is unknown, so its row says "on battery, level
  unknown" or "on power" (Sightline's `OnExternalPower`).
- **The card has the good film.** The card records 1080p30 while the live picture is
  640×360. After a show, "Fetch the camera's own film" copies the take's clip from the card
  and aligns it by the flash code. Reading the card ends the live picture, so this only
  happens after the show.
- **Ideal uses.** Audience view, Film only, or Second view clamped high in a corner, where its
  wide lens sees the whole room. Its own Wi-Fi also lets it sit anywhere without a cable.

## UI and UX

### Setup: the Cameras card (replaces the single Camera card)

```text
CAMERAS                                                      [+ Add a camera]
 [thumb]  Wall camera      MAIN          * live 30 fps, 0.4 s behind    [Look] [...]
 [thumb]  Sofa (action)    AUDIENCE VIEW * live 12 fps, 0.9 s behind    [Look] [...]
                                           on battery, level unknown
 [thumb]  Desk webcam      DRAWING       o asleep until hand paint plays
```

- Each row has a live thumbnail, a name you choose, a role chip (a pill) and one status line
  in plain words: lag, fps, busy (camera held off), "the Sightline app has it", or "needs the
  second Wi-Fi adapter".
- "..." opens: change role, rename, take it out, look through it full size.
- The role is chosen from what you want ("fill what the main camera misses", "where people
  sit", "only film the show"), never from jargon.

### Add a camera: one sheet, two kinds

- **Webcam or phone.** This is today's device list. Pick one, and it is live in the row at
  once.
- **Action camera (Wi-Fi).**
  1. "Look for cameras" lists `ActionCam_*` with its signal.
  2. The adapter to use is chosen for you, with what that costs said before anything
     happens, in Sightline's wording. For example: "This joins the camera on the USB Wi-Fi
     adapter. Your phone camera stays on the built-in one." Or the blocking case: "Your
     only Wi-Fi adapter carries the wall camera. Plug in a second adapter to use this
     camera."
  3. Password, defaulting to Sightline's, then Connect.
  4. A lag measurement of a couple of seconds, with the projectors stepping black to white.

### Placing a second camera: the room shows you where

After adding a Second view, the projectors light up what the main camera cannot see, in
signal colour, on the real walls and objects. The sheet says: "Point the new camera at the
lit patches." The patches come straight from the main scan: projector pixels no Main pixel
reaches. You aim by looking at the room, and the new camera's live thumbnail confirms it sees
the patches. "Done" runs a quick coarse scan of only that camera and reports, for example:
"The side camera sees 18% that the wall camera cannot (the box's left face, under the shelf),
and they agree within 0.4 px everywhere both see." Placing an Audience view needs no
patches. The sheet says: "Put it where people will stand, at eye height."

### Scanning with several cameras

- The scan sheet shows a small tile per camera beside the progress bar. A camera that falls
  behind shows its lag on its tile, and the scan waits for it rather than losing it.
- Afterwards, the summary has one line per camera saying what it added: blind spots filled,
  glare read through, bounced light caught.

### Map: "Seen from"

The Map step gets a "Seen from" switch: Main | <each other camera> | Projector. Outlines are
drawn in any view, mapped through the projector. You can drag a corner in whichever view sees
it best; the side view is the one for the box's left face. Areas seen only by another camera
are hatched in the Main view: "seen only from Side".

### Show, record and status

- The status bar gets one small dot per camera; hovering says how it is doing.
- Settings has "Record every show through: [x] Wall camera [x] Sofa (action)", and "Cut the
  angles together to the music" is on when there are two or more.
- After a take with an action camera, its toast offers "Fetch the camera's own 1080p film".

### Lab and the phone remote

- `GET /lab/cameras.json` lists cameras with role, status, lag and size.
- `/lab/camera.png?camera=side` gets one camera's picture; it defaults to Main, so every
  existing call keeps working.
- `{"do":"camera","camera":"side",...}`.
- `/lab/scan/<projector>/<camera>/<image>.png`.
- The phone remote shows the Audience view as "the audience's view" while you walk around.

## Data

- **Project.**
  - `CameraSetup` keeps `device` as Main and `draw_device` as Drawing. A new
    `views: Vec<CameraView>` holds the rest: `CameraView { id, name, kind, role }`, where
    `kind` is `Device { device }` or `ActionCam { ssid, adapter }`.
  - It is optional with a serde default, so there is no schema bump.
  - Content sources name a camera by view id or device, as today.
- **Scans.**
  - `<show>.scan/<projector>/` stays Main's, exactly as now, so old shows load unchanged.
  - Each other camera's scan of that projector goes to `<projector>/views/<camera-id>/`,
    with the same files (cam2proj.png, white, black, sharp, scan.toml).
  - `ScanData` gains `views: Vec<ViewScan>`; the store stays keyed by projector.
  - Merged results live in projector space: `reached` (any camera), `best` (the camera per
    projector pixel), `unsure` (views disagree).
- **The hub** already keeps a stream per device. What changes is the folding: `status()` per
  camera, `current()` gone, `camera_device()` replaced by `camera(role)`, and `camera_busy`
  per camera.

## Bugs found while reading (one-camera assumptions, now)

- `moved.rs` compares `CameraHub::current()` against the scans. With the desk webcam open,
  that can be the wrong camera, and a "camera moved" can be read from the desk webcam. Use
  Main by name, and check `ScanInfo.camera` matches.
- Hand paint maps `draw_device` pixels through Main's scan (`room.rs`), which is only right
  when the drawing camera is Main.

## Order

1. `multicam-moved-uses-main` and `multicam-paint-maps-its-own-camera`: the bugs, small.
2. `multicam-model`: roles, `views`, hub per camera, `camera(role)`. Everything else rests on
   it.
3. `multicam-cameras-card`: the Setup card and the Add sheet for webcams and phones.
4. `multicam-scan`: every view camera joins the scan, paced per camera, saved per view.
5. `multicam-merge`: blind spots, glare, bounced light, best focus. It feeds
   `unreached-areas` and `troubles-on-surfaces`.
6. `multicam-actioncam-backend`, then `multicam-actioncam-wifi`: the Sightline protocol in
   Rust, then joining by adapter. These can run alongside 3–5.
7. `multicam-place-by-light`: the lit-patches placement.
8. `multicam-moves-told-apart`.
9. `multicam-map-seen-from`.
10. `multicam-lens-from-scan`.
11. `multicam-audience-view`: after `whole-room-canvas` lands.
12. `multicam-record-angles`, then `multicam-cut-to-music` and `multicam-actioncam-card-film`.
13. Later: `multicam-stereo-depth`, `multicam-touch`, `multicam-people-in-beam`.

## Open questions

- The action camera's real latency and how steady it is: measure it on the rig first. If it
  wanders by more than a frame, scan pacing per camera must re-measure during the scan.
- Whether the rig has, or can get, a second Wi-Fi adapter. Until it does, the action camera
  can only be used with Main on a cable or a wired phone.
- Main's role could move to another camera after a scan (rescan needed). The design allows
  it; the first version can refuse.
