---
id: main-actioncam-keeps-its-adapter
title: A Main-role action camera opens with its Wi-Fi adapter binding
status: open
priority: 3
area: camera
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-core/src/project/camera_slot.rs]
depends: []
added: 2026-12-14
---
LumapApp::camera_device (crates/lumap-app/src/editor/live.rs) opens a camera slot whose role is Main by slot.kind.device_name(). For an action camera that is the bare address (192.168.100.1), which loses the ?bind=<adapter> part that CameraKind::stream_key() adds, so on a computer with two Wi-Fi adapters the main action camera's RTSP and keep-alive may go out of the wrong adapter. Extra cameras already open by CameraSlot::hub_key() / stream_key(). Done: camera_device resolves a Main ActionCam slot by its stream key (CameraSlot::hub_key may then return stream_key for every role), the busy checks use the same key, and a test shows a Main ActionCam slot with adapter Some("Wi-Fi 2") is opened as actioncam://192.168.100.1?bind=Wi-Fi%202 (or whatever stream_key gives) while a Main Device slot still opens by its device name.
