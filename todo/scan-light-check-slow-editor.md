---
id: scan-light-check-slow-editor
title: The scan says when the editor is too slow to time its stripes
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/scan]
depends: []
added: 2026-12-09
---
A scan at 2 fps (every idle ambient film decoding) failed with 'The camera did not see wall's light go on and off', which pointed at the camera instead. Done: before the first pattern the scan checks the frame rate and, under about 20 fps, refuses and names what is slow (the breakdown the 'show runs at N frames a second' warning already gives).
