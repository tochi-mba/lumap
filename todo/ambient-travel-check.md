---
id: ambient-travel-check
title: The app refuses a pet that teleports: track checks on ambient_put
status: open
priority: 3
area: lab
files: []
depends: []
added: 2026-12-08
---
A film's track.json says where its character is each frame. lab-runs/shared/travel.py checks it (one place at a time, hidden trips as long as the walk, back the way it went, nothing faster than a leap). Make it part of the app: ambient_put with a sound or film that has a track checks it and answers with the breaks, so no teleport reaches the wall.
