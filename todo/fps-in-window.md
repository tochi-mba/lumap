---
id: fps-in-window
title: The frame-rate breakdown in the window
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-09
---
The 'show runs at N frames a second: show X ms, windows Y ms, waits Z ms' warning is only in the log; that is how a 2 fps bug was found. Done: a small status readout (fps, the slowest part, which sources cost most) with a warning colour under 30 fps.
