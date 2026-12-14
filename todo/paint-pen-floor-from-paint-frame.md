---
id: paint-pen-floor-from-paint-frame
title: Paint with light: the pen lifts over existing paint where projector white saturates the camera
status: open
priority: 3
area: vision
files: [crates/lumap-session/src/vision.rs, crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-14
---
The spot tracker (vision.rs run, lit_floor) is told what a painted projector shows as a coarse expectation refreshed every 150 ms at 160 by 90. Where the projector's own white saturates the camera, a torch held over paint already on the wall cannot be told from the paint, so the stroke breaks there: a person painting over their own lines sees gaps. Read the paint source's own latest frame (its canvas, at full resolution and current to the frame) for the floor instead of the downsampled expectation, and treat pixels where the floor is at or near camera saturation as unknown rather than dark (hold the pen state across them for a few frames). Done: a vision test with a FakeCamera where a bright spot crosses a saturated painted region keeps one continuous stroke (no lift), and the existing the_spot_floor_is_the_brightest_any_projector_lights_each_pixel still passes.
