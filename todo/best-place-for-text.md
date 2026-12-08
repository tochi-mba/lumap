---
id: best-place-for-text
title: Rank surfaces for where a picture reads by day
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/scan/surface.rs]
depends: [troubles-on-surfaces]
added: 2026-12-08
---
Content reads where a surface is sharp and stays dark with the projector black (the rig:
under the counter black 21 and sharp, the wall black 152). The scan knows both per surface.
Suggest "the best place for a clock" and rank surfaces for daytime contrast in the Content
step and the show maker.

Done: ranking function with tests, shown in the UI.
