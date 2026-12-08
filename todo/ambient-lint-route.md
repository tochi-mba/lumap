---
id: ambient-lint-route
title: The lab checks an ambient frame against the room: borders, caps, smears
status: open
priority: 2
area: lab
files: []
depends: [room-features]
added: 2026-12-08
---
lab-runs/shared/lint.py (border, digit band, lamp/box/ledge/worktop caps, a smear across a ledge) is a designer's script. Make it a lab route that reads the show's own features and surfaces, so any film put on with ambient_put is checked before it goes on the wall, and the Ambient card shows the failures.
