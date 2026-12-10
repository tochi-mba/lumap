---
id: test-golden-scenes-widgets-optics
title: Add golden image and GPU parity tests for Scenes, Illusions, Optics, Companion, and Vision
status: open
priority: 2
area: render
files: [crates/lumap-render/tests/golden.rs, crates/lumap-render/src/focus/gpu.rs, crates/lumap-sources/src/companion.rs, crates/lumap-vision/src/unreached.rs, crates/lumap-vision/src/room_features.rs]
depends: []
added: 2026-12-10
---
Add golden PNGs and GPU parity tests for all 21 Scenes, all 7 Illusions, all 45 LOOKS rendered end-to-end through SourceSet and Scene, combined RoomOptics (blur plus cast shadow plus ambient washout) GPU parity, Companion AvatarStyle/mood/vision-masking styles, NowPlaying/DeviceStatus widget styles, and synthetic-room tests for unreached and room_features. Done when golden and parity suites cover every built-in generator, widget, and room simulation path.
