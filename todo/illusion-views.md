---
id: illusion-views
title: Viewpoints for 3D illusions in the app
status: open
priority: 2
area: ambient
files: []
depends: []
added: 2026-12-08
---
A 3D illusion (the floating globe in the doorway) is drawn for where people stand, from a close-up scan's camera<->projector pairs. Today that is done by scripts in lab-runs. Wanted: a 'viewpoint' the project keeps (named spots, each with its scan pairs and white/black photos), a lab route to scan one (box, bits) and a piece content that draws a 3D object (sphere with a texture, a box hole, a sprite in a 3D position) for a chosen viewpoint, rendered live on the GPU instead of baked into a film. Done: the globe piece made in the app from the doorway viewpoint matches the baked film; a second viewpoint can be added and compared.
