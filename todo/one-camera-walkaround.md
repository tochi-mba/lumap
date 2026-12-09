---
id: one-camera-walkaround
title: Walk one camera around the room: guided multi-view scans
status: open
priority: 1
area: scan
files: []
depends: [multicam-model]
added: 2026-12-09
---
On the rig the owner moved one phone to four spots and asked each time whether another view was worth it; the views were scanned and fused by hand (lab-runs/20261209-angle2..4, 20261209-twoview). Wanted, in the app, with ONE camera:
1. Walkaround mode: after the first scan the app says where to put the camera next, from what the views so far cannot see (doubt map, glancing or hidden edges, faces seen by only one view, the side of the room not yet covered) and from the seats the user marks.
2. Live framing check before each scan: overlay the projected area on the camera picture, warn about blockers (a knee, a chair, a laptop screen), daylight too strong, the picture cut off; 'Good spot' only when the projection is in frame.
3. Measure the camera's lag at every new spot (it changed from about 1 s to about 3 s when the phone moved to the bed on Wi-Fi and the first scan there decoded 604 px) and pace the scan by it.
4. Each spot is kept as a view of the same projector (projector pixels are shared), detected automatically when the picture no longer matches the last view ('new spot or bumped?').
5. Fuse all views into one fit of every surface (per-edge, per-view quality weights), flag disagreements and moved objects, optionally solve 3D planes.
6. 'I watch from here': mark a view as a seat; depth illusions aim at the chosen seat, everything else is checked for every view (any-angle rules in the lumap-show skill references/any-angle.md).
Done: a FakeRig walkaround with three camera poses suggests the next pose, scans each, fuses to faces within 1 px of the truth, and a kittest drives it.
