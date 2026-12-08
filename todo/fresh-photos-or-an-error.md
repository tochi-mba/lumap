---
id: fresh-photos-or-an-error
title: Lab photos are fresh or refused: no frozen or stale frames
status: open
priority: 1
area: lab
files: [crates/lumap-app/src/editor/lab/mod.rs, crates/lumap-app/src/editor/camera.rs]
depends: []
added: 2026-12-08
---
About 70 % of the designers' preview photos on the rig were bad: byte-identical frozen frames,
another client's frame (the camera lags), or 503s, and a preview reported success on a frozen
frame. Wanted: `GET /lab/camera.png` returns only a frame captured after the request; a header
with the capture time and frame counter; frozen detection (N identical frames in a row) shown
as camera "frozen" in `/lab/state`, refusing photos instead of serving stale ones. Ideally a
score of how well the photo matches what the scan predicts the camera should see.

Done: tests with a frozen and a lagging fake camera, docs/lab.md.
