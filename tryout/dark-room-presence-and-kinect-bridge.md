---
id: dark-room-presence-and-kinect-bridge
title: Dark-room presence and several hands over OSC (the Kinect depth bridge is not built)
status: untested
priority: 2
area: scan
gear: [webcam, projector]
session: camera-and-scan
todos: [kinect-decide-wire-or-say-not-yet, vision-ir-dark-room-presence-and-hands]
added: 2026-12-18
last_tested: ""
---

**The Kinect part of this sheet cannot be tried.** The Kinect bridge is a stub: nothing in
lumap starts it, the helper program (`tools/lumap-kinect-bridge`) sends empty data and never
reads the sensor, and the installer does not ship it. Plugging in a Kinect gives lumap its
colour picture only, like any webcam. The to-do `kinect-decide-wire-or-say-not-yet` is where
the owner decides whether to build it or take it out. Do not buy or wire a Kinect for this
sheet. What can be tried today, with an ordinary webcam, is below.

Takes about 20 minutes. You stand in the projector's light: do not look into its lens.

## Setup

- A dark room with the projector on, and a webcam (or the phone as a camera) that sees the
  wall and the space in front of it. A scan of the room made with that camera.
- A show with an ambient scene. In **Ambient**, on the *Ambient scene* card under the room
  switch, tick *Wake on camera motion*.
- To watch the messages: any OSC monitor on this computer, listening where lumap sends. The
  addresses are listed in **Perform**, tab *Control*, section *OSC addresses*.

## Steps to try

1. Walk out of the room for the time set under *Rest after quiet*. *See:* the badge beside the
   switch says **Presence: Resting**, and the wall dims to its clocks.
2. Walk back in, with only the projector's light on. *See:* **Presence: Greeting**, then
   **Presence: Active**; the scene comes up.
3. Sit still in the light for two minutes. *See:* the badge stays **Active**; no bar says the
   projector was bumped.
4. Hold one open hand up to the camera. *See:* **I see someone** beside the badge. In the OSC
   monitor: `/lumap/hand/0` with x, y, pinch and seen.
5. Hold up two hands, or stand two people side by side. *See in the monitor:* `/lumap/hand/0`
   and `/lumap/hand/1`, each following its own hand.
6. Cover the camera's lens for ten seconds, then uncover it. *See:* the badge holds what it
   last knew; nothing wakes or sleeps because of the gap.

## What good looks like

- Standing or sitting still in the beam never counts as a moved projector, and never locks
  presence.
- A moving look or a blinking clock on the wall never wakes an empty room.
- Each hand keeps its number until it leaves the picture; the numbers follow the real hands
  smoothly.
- A hand that has gone is reported as not seen within about a second and a half, and nothing
  it held stays held.

## What a fail looks like, and what to note

- An empty room that wakes by itself, or a room that goes dark with somebody in it.
- Two hands that swap numbers, or a hand that jumps to a corner of the picture.
- Note: how dark the room was (a phone photo with the lights as they were), which camera, the
  badge's words, a few lines from the OSC monitor, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Pitch dark, with a black wall: the badge should say **Presence: Cannot see**, not Dark.
- Two people crossing in front of the wall: do the hand numbers stay with their people?
- *Less sensitive*, *Normal* and *More sensitive* on the card.
- Unplug the camera: **Presence: Manual only**, and the scene stays as bright as it is set.

## Back to normal

- Untick *Wake on camera motion* if it was off before. Close the OSC monitor.

## Where this stands

- Not built yet, and not to be tried: starting `lumap-kinect-bridge`; depth and skeleton
  joints on `/lumap/stage/body/<id>/joint/<idx>`; a viewer's eye on `/lumap/stage/viewer/0`
  (the list of OSC addresses in lumap says *Planned, not sent yet* for both); falling back from
  the depth bridge to the webcam; the bridge reconnecting. To-do: `kinect-decide-wire-or-say-not-yet`,
  and after it `kinect-bridge-says-why-it-stopped`, `kinect-bridge-socket-blocks-on-windows`
  and `kinect-empty-mask-must-not-mean-nobody`.
- `/lumap/stage/touch/<id>` is sent, but for somebody staying in a camera zone, not for a
  finger on the wall: this sheet used to say otherwise.
- The three to-dos this sheet used to name (`vision-osc-multi-hand-touch-and-viewer`,
  `kinect-dark-room-bridge`, `external-depth-and-body-input`) never were in `todo/`.
- Open to-dos for the dark: `vision-ir-dark-room-presence-and-hands`,
  `hands-no-false-signs-in-a-full-room`.
