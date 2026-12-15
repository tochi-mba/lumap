---
id: use-my-phone-as-a-camera
title: Use my phone: from 'I have a phone' to a picture in a minute
status: open
priority: 1
area: camera
files: [crates/lumap-control/src/web/mod.rs]
depends: []
added: 2026-12-15
---
Only the guide: the card, the two questions and the words for each phone (small). lumap's own page
that turns a phone into a camera is phone-page-is-a-camera.

What is wrong: **With no webcam on the computer, the card offers no way to add any other camera.**
Seen in the code: `camera.rs:75-88` stops before *+ Add camera* and *Action camera Wi-Fi*. Nothing
anywhere says how a phone becomes a camera.

The plan: Use my phone.

**What:** **Use my phone** on the Camera card, always there, also with no webcam.
**Why you would notice:** from "I have a phone" to a picture in about a minute, with words for
your phone.
**How:** it asks one thing, **Android** or **iPhone**, then offers the shortest honest way first:
- *Android, Windows 11:* Settings > Bluetooth & devices > Mobile devices > *Use as connected
  camera*. No extra app to buy. lumap watches the list and says "Found your phone".
- *Android 14 or later with a cable:* choose *Webcam* in the phone's USB menu. Steadiest, least
  delay.
- *iPhone:* Windows has no way of its own, so an app that makes the phone a webcam is needed. Name
  none as best until someone has tried them; their free versions differ.
- *No app, either phone:* scan a code; lumap's own secure page opens, asks for the camera and
  shows `camera-proves-it-sees-the-wall`'s dots over the picture. Build this second, as **Try
  it**. The page draws the rear camera to a canvas and posts 1280x720 JPEGs, one at a time, newest
  wins, with the time of each. On the laptop it is one more `CameraBackend`, key
  `phonecam://<id>`, next to `actioncam://`, with the JPEG reader the action camera already uses.
  It needs its own listener: the remote reads one request at a time and 64 KB at most
  (`web/mod.rs:554-559`, `685`). On Android it locks exposure and focus once aimed
  (`applyConstraints`, where `getCapabilities` lists them); on iPhone it says plainly that it
  cannot.
**Files:** new `panels/steps/phone_camera.rs`, `live_input/camera/phonecam.rs`,
`lumap-control/src/web/camera_in.rs`, `assets/phone-camera.{html,js}`, `roles.rs` (a *Camera* link
that can do nothing else), `camera.rs:75-88`.
**Needs:** the secure page (exists). A test on a real iPhone and Android, inside
`remote-phones-stay-awake-and-talk`.
**Risk and fallback:** the page must stay open and lit; leaving it pauses the picture, and lumap
says so. If iPhones refuse the home-made certificate, offer the page on Android only. Pictures
stay on the home network.
**Done when:** with an empty camera list the card shows the button; a test posts JPEGs and gets
frames from the hub; on a real Android the page gives 15 pictures a second and its delay is shown.
**Size:** guide small, page large. **Value** 5. **Sure** guide 5, page 3.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
