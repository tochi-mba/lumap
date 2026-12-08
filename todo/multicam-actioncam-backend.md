---
id: multicam-actioncam-backend
title: The Sightline action camera as a lumap camera, in Rust
status: open
priority: 1
area: camera
files: [crates/lumap-sources/src/live_input/camera/mod.rs]
depends: []
added: 2026-12-08
---
Port Sightline's protocol (../sightline docs/PROTOCOL.md, RtspClient.cs, RtpJpegReassembler.cs, CameraSession.cs on its main): RTSP on 192.168.100.1:8080, RTP/JPEG over UDP with the firewall punch, GPSOCKET held open on 8081, sockets bound to the adapter's own address. A CameraBackend whose stream yields 640x360 frames; one client only, so 'the Sightline app has it' is a clear status. Measure its real latency on the rig first. Test with Sightline's protocol/golden captures. See docs/plans/multi-camera.md.
