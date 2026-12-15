---
id: camera-busy-by-slot-id-closes-the-camera
title: Holding one extra camera off by its slot id really closes it
status: open
priority: 3
area: camera
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/lab/rig.rs]
depends: []
added: 2026-12-15
---
set_camera_busy(Some(id), true) keeps the id and calls hub.close_device(id), but the hub knows cameras by CameraSlot::hub_key, so for a slot id nothing closes: the camera stays open while the lab says it is held off (the phone is taking a call). Done: the id is turned into the hub key first, the way resolve_slot_device does, and a test with an extra camera held off by its id sees its stream closed and opened again after.
