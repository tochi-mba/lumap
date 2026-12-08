---
id: island-light
title: Real objects keep their light inside the border
status: open
priority: 2
area: ambient
files: []
depends: []
added: 2026-12-08
---
The 90 px border rule darkens the lamp (all but its upper-left quarter) and most of the box, though the light there lands on the objects. Wanted: world.json islands (lamp, box) where lint.py allows light inside the outline, and the same exception in the app's border check if one is added. Done: a lamp illusion lights the whole ball and lint passes.
