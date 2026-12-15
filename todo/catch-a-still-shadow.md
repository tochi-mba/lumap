---
id: catch-a-still-shadow
title: Take a person's shadow cleanly, even from a camera that runs late
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: [what-the-camera-should-see]
added: 2026-12-15
---
Groundwork for the shadow effects. Fault, read in the code: shadows are judged against what the
projector shows now, with no allowance for the camera's delay (LumapApp::shadow_inputs in
live_camera.rs). With a phone camera that is up to 1.5 s late, a moving picture makes false
shadows.

The comparison itself (what the projector showed when the picture was taken, the delay, a phone
that changes its exposure) is what-the-camera-should-see; use its answer in `shadow.rs` here. What
this task adds is a catcher for effects that take a shadow: a pool of steady light that
fades to black on all sides well before the frame ends (today's backlight fills the whole frame
and draws its rectangle), and a shadow is only taken once it has kept its shape for about a
second.

One projector cannot put light inside a person's shadow: that light lands on their back. Effects
draw round it, beside it, or after the person has gone.

Done when: a test with a camera 1.5 s late and a moving picture finds no shadow where nobody
stands, finds one that stands still within 1.2 s after the delay, and the pool is black at the
frame's edge.
