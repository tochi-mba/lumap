---
id: docs-names-missing-from-the-docs-1
title: 97 names on the screen that no docs page mentions: Get started, Rig and Design
status: open
priority: 2
area: docs
files: [docs/rig/alignment.md, docs/rig/camera.md, docs/rig/scan.md, docs/rig/several-cameras.md, docs/rig/controllers.md, docs/rig/sticks-and-rumble.md, docs/rig/colour.md, docs/rig/edge-blending.md, docs/design/surfaces.md, docs/design/whole-room.md, docs/design/focus-map.md, docs/design/align-lock-order.md, docs/design/canvas.md, docs/design/masks-and-pins.md, docs/design/room-effects.md, docs/design/creatures-and-illusions.md, docs/get-started/wall-sim.md, docs/get-started/top-bar.md, docs/get-started/files.md]
depends: []
added: 2026-12-15
---
From the keyword audit of 2026-12-15 (every string on the app's screens looked up on every page of
`docs/nav.json`, What's new and the landing page).

What is wrong: these names are in the app and on no page. A person who meets one finds nothing in
the search: a hole in the docs, not only in the links.

What to do: on the page named, say what the thing does and when you would want it, in the step or
table where it belongs. Read the code or the tooltip first; write the name as the screen does, so
`cargo xtask check-docs` holds it. Names that belong together (the choices of one list) share one
line or a table. If docs-rewrite-* is being done on that page, do it there and delete the line here.
A name that turns out to be nowhere a person can see goes into the ordinary names of
docs-links-4-check-every-name-has-a-state with that reason.

- docs/rig/alignment.md: Re-fit; Redesign; Redesign ambient layout; Apply redesign; Hand to lab;
  Ignore; Let it go
- docs/rig/camera.md: Keep the camera open; Hold it open; Release it back to lumap; Mark it busy
  for another app; Look for cameras again; Main room view (canvas, map, checks); Hand tracking &
  desk paint; Record another angle of the show; Fill blind spots & glare during scans
- docs/rig/scan.md: Play the reveal on the wall; Show the trouble spots; Fix it with Claude; Fix
  the scan with Claude; Shade the relief; Too-bright; Try an effect on the wall
- docs/rig/several-cameras.md: Good spot - take the photo; Not great here - see below; Wall seen
  once; Seen twice; Seen 3+ times; Your seat
- docs/rig/controllers.md: Find it with the camera; Rumble it once; Flash its light; Stop placing;
  Forget its place
- docs/rig/sticks-and-rumble.md: Clip pulse rate; Clip duty; Clip waveform; Keyframe ease; Save
  clip with the show; Door slam; Show controller diagram
- docs/rig/colour.md: Red gain; Green gain; Blue gain
- docs/rig/edge-blending.md: This projector, fading out; Its neighbour, fading in
- docs/design/surfaces.md: Brighten (add); Light (screen); Darken (multiply); Also called;
  Arrange; A picture of its own; Crop preview
- docs/design/whole-room.md: Mirror left and right; Cover the whole projector; Square, with a
  checkerboard
- docs/design/focus-map.md: Show unreached shadows
- docs/design/align-lock-order.md: New group from selection; Group selected surfaces; Ungroup;
  Move to group; Align all
- docs/design/canvas.md: AI zones; AI dead zones; Alignment grid on the canvas (G); Photo opacity
- docs/design/masks-and-pins.md: Show only inside this cut-out; Hide inside this cut-out; Turn
  into a window; Turn into a cut-out
- docs/design/room-effects.md: Draw with; Torch or laser; Webcam hand (pinch to draw); Ledges and
  corners; Light and dark; Width (px); Fade after (s, 0 keeps); Default falling poem
- docs/design/creatures-and-illusions.md: Remove waypoint; Choose a ledge
- docs/get-started/wall-sim.md: Measured Scan Light; Midnight (0%); Dim Lamp (25%); Daylight
  (80%); Follow Canvas; Flip wipe axis; Respect Hold Wall; Always on Top (Detached); Lock Aspect
  Ratio; Pin virtual controller here; Clear controller pin; Clear every lamp's place; Room light
  level
- docs/get-started/top-bar.md: Let the wall go live again; Pushed changes to wall (fade)
- docs/get-started/files.md: Show the start page when lumap opens; Browse ffmpeg path

Their lines in docs/ordinary-names.txt (under "on no page yet") move to the first heading, or go when
the name becomes a term.

Done when: each name above is found by the docs search on its page, and `cargo xtask check-docs` and
`check-site-docs` pass.
