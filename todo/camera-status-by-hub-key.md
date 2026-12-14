---
id: camera-status-by-hub-key
title: Camera status checks look cameras up by the key the hub opened them by
status: open
priority: 3
area: camera
files: []
depends: []
added: 2026-12-14
---
Every camera slot is now opened by CameraSlot::hub_key() (the stream key: actioncam://host:port?bind=ip for an action camera), but a few places still ask the hub about a slot by slot.kind.device_name(): lab/images/mod.rs cameras_json, lab/rig.rs resolve_slot_device (its busy check and the device it returns), lumap-session state/live_checks.rs preflight_cameras, and CameraSetup::camera_for in lumap-core project/camera.rs. For an action camera they read Off (or open a second stream by the bare address). Done: they use hub_key(), with a test of an action camera slot that is On reading on in /lab/cameras.json and the go-live camera check.
