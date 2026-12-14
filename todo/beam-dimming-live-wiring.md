---
id: beam-dimming-live-wiring
title: Eye-safe beam dimming: feed the side camera's beam mask into each projector's scene
status: open
priority: 2
area: vision
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-core/src/project/camera_slot.rs]
depends: []
added: 2026-12-14
---
The renderer dims what Scene::beam marks (BeamRaster, oracle and post.wgsl agree, tested) and lumap_session::vision::beam_raster turns a SecondView camera's live picture into that raster through its scan (scan.views). Left: an 'Eye-safe beam dimming' toggle on a SecondView camera slot (a serde-default bool on CameraSlot, with its inspector checkbox), the second camera's frames reaching a worker (the camera hub stream for that slot, never a second open), what the projector shows in that camera's pixels (as spot_inputs does for the main camera), and the frame loop setting scene.beam for the projector before it is drawn. Done: a UI test toggling it, and an app test where a FakeCamera person blacks out the projector pixels behind them.
