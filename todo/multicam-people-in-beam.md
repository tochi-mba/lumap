---
id: multicam-people-in-beam
title: Dim the light on people standing in a projector's beam
status: open
priority: 3
area: render
files: [crates/lumap-vision/src/shadow.rs]
depends: [multicam-merge]
added: 2026-12-08
---
A side camera sees a person between projector and wall, which the main camera behind the projector cannot tell from the picture. Black the projector's pixels on them: kinder to eyes, and the shadow disappears. See docs/plans/multi-camera.md.
