---
id: picture-drifts-when-left-up
title: A picture left up for days moves a little, so it does not mark the screen
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient.rs]
depends: []
added: 2026-12-22
---
Split off rumble-goes-through-the-command-bus on 2026-12-22, where it was one wish in a sentence: pixel drift for a picture left up for days.

A still picture that stands on a screen for days can leave a faint mark behind. Wanted: after some hours of the same still picture, the ambient scene's picture moves by a pixel or two, slowly enough that nobody sees it move, and never outside the mapped surface. Look first at what the scene's pieces already move by themselves: only what stands still needs this. A widget's own drift is part of widgets-drawn-for-the-wall: do not move a widget twice.

Done looks like: the offset is a pure function of the show clock, tested over several days: at most 2 pixels, never a jump, zero during a show, a scan and the check that the projector has not moved. Blackout stays black. A rendering change keeps gpu_matches_software_oracle green.

## Docs & ADRs to update

- docs/ambient/room-switch.md, CHANGELOG.md.
