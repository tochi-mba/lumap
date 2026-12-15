---
id: beam-dimming-on-the-real-rig
title: Beam dimming keeps real people out of the light, checked in a real room
status: open
priority: 2
area: vision
files: [docs/presence.md]
depends: []
added: 2026-12-15
---
Beam dimming (crates/lumap-session/src/beam.rs) was written and tested with made-up pictures only. Needs the rig and a person: a second camera scanned with the projector, the show playing, somebody walking into the beam, standing still in it, and leaving. Check that they go dark, how long after they step in (the camera's lag adds to it), that an empty room is never dimmed by the show's own changes or by daylight, and that unplugging the camera turns the projector black. Tune the thresholds at the top of beam.rs if needed. Done: the measured delay and what was tuned are in docs/presence.md, which says today that it was not tried on people.
