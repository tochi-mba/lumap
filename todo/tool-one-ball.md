---
id: tool-one-ball
title: Set-up tool: One Ball, see lost frames and hear a slow speaker
status: open
priority: 3
area: library
files: [crates/lumap-session/src/pace.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
Kind: tool. Goes on: the whole projector.

Pitch: A white ball bounces on your real shelf with a click: if it splits into a red one and a
blue one, frames are being lost, and if the click comes late, your speaker is slow.

The moment: You slide one control until the sound lands with the ball, and from then on every show
is in time.

How it works: It is two balls. The red one moves one step for every picture lumap draws; the cyan
one moves by the clock. Red and cyan light add up to white, so in step they are one white ball.
Each lost frame leaves red a little behind, and the gap grows so that it can be seen from the
sofa; they meet again every ten seconds and a number says how many were lost, with the part of
lumap that was slow. The click plays through the same path as the songs. Bluetooth speakers are
often a fifth of a second late, and I found no setting for that in lumap today. No scan: it
bounces on the bottom of the picture. With a scan it lands on a real ledge.

Settings: `Sound delay` (0 to 500 ms, default 0, saved for this computer); `Test` (picture / sound
/ both, default both).

Built from: `percentiles`, `Costs::bottleneck` and `Pace` in `crates/lumap-session/src/pace.rs`;
`RoomFields::anchors.ledges`; the mixer in `crates/lumap-sources/src/audio/mixer.rs` and
`sink.rs`, which already allows for how late `ffplay` is but not for the speaker after it.

Hard part: "Lost" needs a right number of frames to compare with. Use the display's refresh rate
if it is known, otherwise the steadiest five seconds seen, and say which was used.

Done when: a test with one late frame in a hundred opens exactly that gap, and the saved delay
moves the place the jukebox reports by the same amount; on the rig, a Bluetooth speaker is set by
ear in 20 seconds.

Size: small to medium. Wow: 3.
