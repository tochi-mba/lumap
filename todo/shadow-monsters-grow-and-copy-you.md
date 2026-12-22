---
id: shadow-monsters-grow-and-copy-you
title: Shadow monsters grow horns and a tail, and a bigger late shadow beside yours copies you
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/shadowplay.rs, crates/lumap-vision/src/shadowplay/keep_out.rs]
depends: [shadow-tricks-keep-out-of-faces]
added: 2026-12-22
---
Split from shadow-tricks-keep-out-of-faces, which moved the light out of the shadow and put the eyes and teeth beside it. What is left is the trick itself: spikes, claws and a tail that grow out of the edge below the head line, and a second, bigger shape beside the shadow that copies it late, with the eyes in it. The later the camera, the more of the trick lies in the late copy. The rim of Shadow fill and the horns also answer to the music (a loud passage grows them).

Everything is drawn through KeepOut::open in shadowplay/keep_out.rs, the one place that says where light may go; never draw around it. The late copy has to be a light shape: one darker than the lit wall reads as a shadow to the camera. Horns on the head itself are ruled out by the head line.

Done when: people_tests.rs and the room test pass unchanged with the new shapes on, no more than three flashes a second, and room_fx_sheets --film 20 stays under 8 ms a frame.

## Docs & ADRs to update

- User documentation pages: `docs/design/room-effects.md` (Shadow fill and Shadow monsters).
- UI copy, glossary & validation: the blurb in `crates/lumap-core/src/project/camera.rs`; rebuild `site/`.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: `CHANGELOG.md`, `docs/reference/whats-new/0-16.md`. Try-out: `tryout/still-shadow-with-a-late-phone-camera.md`.
