---
id: multicam-record-angles
title: Record every chosen camera, lined up by a flash code
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/record/app.rs]
depends: [multicam-model]
added: 2026-12-08
---
Settings choose which cameras film; each gives <show> - take NN - <camera>.mp4. At the start the projectors flash a short code every camera sees, so angles line up even from cameras with no clock. Lifts the recorder's 'never a second camera' rule. Done: FakeRig test with two cameras. See docs/plans/multi-camera.md.
