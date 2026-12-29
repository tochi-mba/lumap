---
id: dark-room-presence-and-kinect-bridge
title: Dark-room presence, plug-and-play Kinect v1/v2 depth, and Game Mode OSC
status: untested
priority: 2
area: scan
gear: [kinect, webcam, projector]
session: camera-and-scan
todos: [vision-ir-dark-room-presence-and-hands]
added: 2026-12-18
last_tested: ""
---

Try plug-and-play Kinect depth sensors (Xbox 360 Kinect v1 and Xbox One Kinect v2) on Windows,
plus dark-room presence with an ordinary webcam. lumap detects connected Kinect sensors and
starts the bundled `lumap-kinect-bridge.exe` helper (beside `lumap.exe`) automatically.

Takes about 25 minutes. You stand in the projector's light: do not look into its lens.

## Setup

- **Windows PC** with lumap installed (confirm `lumap-kinect-bridge.exe` sits beside `lumap.exe`).
- **Kinect v1 (Xbox 360 / Microsoft 1414):** plug into its **12V power adapter** and USB, and
  install **Kinect for Windows SDK v1.8**.
- **Kinect v2 (Xbox One):** plug into a **USB 3.0** controller/adapter with its power adapter,
  and install **Kinect for Windows SDK v2.0**.
- Optional fallback: a webcam (or phone camera) that sees the wall and the space in front of it.
- A projector aimed at the wall and a scan of the room.
- A show with an ambient scene. In **Ambient**, on the *Ambient scene* card under the room
  switch, tick *Wake on camera motion*.
- To watch Game Mode OSC messages: any OSC monitor on this computer listening on the port named
  in Game Mode (default `9001`). The addresses are listed in **Perform**, tab *Control*, section
  *OSC addresses*.

## Steps to try

### A. Plug-and-play Kinect detection and Camera card checks

1. Before installing the SDK (or with the 12V power adapter unplugged on Kinect v1), plug in the
   Kinect and open **Rig** -> **Camera**.
   *See:* the Camera card shows clear guidance for the missing driver, missing 12V power, or
   restarting the sensor instead of failing silently.
2. Connect 12V power and install the matching SDK (v1.8 for Kinect v1, v2.0 for Kinect v2).
   Restart lumap if prompted (or press **Check again** on the Camera card for driver, power, or
   restart states).
   *See:* lumap detects the Kinect automatically and starts `lumap-kinect-bridge.exe`. Toggle
   **Show depth view** on the Camera card to see the live depth preview.
3. With **Kinect v1**, adjust the **Tilt** slider and try **Level** on the Camera card.
   *See:* the sensor head pitches smoothly up and down, **Level** returns it to 0 degrees, and the
   depth preview shifts with it.
4. Set **Wall distance** on the Camera card to match the distance from the Kinect to your mapped
   wall, then walk closer and reach a hand toward the wall.
   *See:* depth frames track your distance and hand-to-wall touches are emitted on Game Mode OSC
   `/lumap/stage/touch/<id>` when your hand enters the wall plane band.

### B. Dark-room presence and beam dimming

1. Turn off all room lights (total darkness, or only the projector's light).
2. Walk out of the room for the time set under *Rest after quiet*.
   *See:* the badge beside the switch says **Presence: Resting**, and the wall dims to its clocks.
3. Walk back into the room in total darkness.
   *See:* **Presence: Greeting**, then **Presence: Active**; the ambient scene comes up even with
   the room lights off.
4. Stand in front of the projector beam (with beam dimming enabled for the sensor/camera).
   *See:* the projector beam dims around your body silhouette and restores cleanly when you step away.
5. Sit still in the light for two minutes.
   *See:* the badge stays **Active**; no bar says the projector was bumped.

### C. Game Mode OSC (body, viewer, and depth hands)

1. Open the OSC monitor on port `9001` (or the port set in Game Mode).
2. Stand in front of the Kinect.
   *See:* skeleton joint messages on `/lumap/stage/body/<id>/joint/<idx>` (`x`, `y`, `z_m`,
   `confidence`) and viewer eye/head pose on `/lumap/stage/viewer/0` (`x`, `y`, `z`, `yaw`,
   `pitch`, `seen`).
3. Raise one hand and then both hands, and touch near the calibrated **Wall distance**.
   *See:* depth hand tracking on `/lumap/stage/hand/<6..11>` (with `z_m` populated), wall-plane
   touches on `/lumap/stage/touch/<id>`, and with a webcam fallback `/lumap/hand/0` and
   `/lumap/hand/1`.
4. Step out of the sensor's view.
   *See:* `/lumap/stage/viewer/0` reports `seen = 0` once when lost, and hands clear within about
   a second and a half.

### D. Webcam fallback check

1. Unplug the Kinect and switch to a regular webcam. Cover its lens for ten seconds, then uncover it.
   *See:* the badge holds what it last knew; nothing wakes or sleeps because of the gap.
2. Unplug the webcam as well.
   *See:* **Presence: Manual only**, and the scene stays as bright as it is set.

## What good looks like

- Kinect v1 and v2 are both detected automatically with zero manual CLI helper launches.
- Missing SDK drivers, unplugged 12V power, or restart needs are named plainly on the Camera card.
- Live depth preview (**Show depth view**), **Wall distance** calibration, and (on v1) **Tilt** /
  **Level** controls respond smoothly.
- Pitch-dark presence and beam dimming work reliably without room lights.
- Skeleton joints, viewer pose, and depth hands arrive steadily on Game Mode OSC and clear cleanly
  when a person leaves.
- Standing or sitting still never counts as a moved projector or locks presence.

## What a fail looks like, and what to note

- Camera card stays blank or silent when the SDK or 12V power is missing.
- `lumap-kinect-bridge.exe` crashes or loops without showing its last error line and **Check again**
  (or **Try again** after helper retries stop).
- An empty dark room wakes by itself, or a room sleeps with somebody standing in front of the Kinect.
- Skeleton joints, viewer pose, or `/lumap/stage/hand/<6..11>` freeze, jump, or fail to send `seen = 0`.
- Note: Kinect model (v1 / 1414 or v2), SDK version installed, USB controller (USB 3.0 for v2),
  exact Camera card wording, a few lines from the OSC monitor, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Unplug the Kinect mid-session and plug it back in: does lumap retry with 4 waits (2, 4, 8,
  16 s) between 5 tries and reconnect cleanly, or recover on **Check again**?
- Pitch dark with only a webcam (no Kinect): the badge should say **Presence: Cannot see**, not Dark.
- Two people crossing in front of the Kinect: do body IDs and `/lumap/stage/hand/<6..11>` stay
  consistent?
- *Less sensitive*, *Normal* and *More sensitive* on the Ambient scene card.

## Back to normal

- Untick *Wake on camera motion* if it was off before. Close the OSC monitor. Leave the Kinect
  aimed or unplug it if finished.

## Where this stands

- Plug-and-play Kinect v1 and v2 detection, bundled `lumap-kinect-bridge.exe` startup, Camera card
  diagnostics (driver prompt for SDK v1.8 / v2.0, 12V power check, restart, **Check again**),
  **Show depth view** toggle, **Wall distance** calibration, Kinect v1 **Tilt** / **Level**
  controls, dark-room presence, beam dimming, and Game Mode OSC
  (`/lumap/stage/body/<id>/joint/<idx>`, `/lumap/stage/viewer/0`, `/lumap/stage/hand/<6..11>`,
  and `/lumap/stage/touch/<id>`) are wired and ready to verify on real Kinect hardware.
- `/lumap/stage/touch/<id>` is sent for both Kinect wall-plane touches and somebody staying in a
  camera zone.
- Open to-dos for the dark: `vision-ir-dark-room-presence-and-hands`,
  `hands-no-false-signs-in-a-full-room`.
