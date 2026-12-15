---
id: action-camera-cut-short-pictures-counted
title: Scans leave out the rows an action camera did not send
status: open
priority: 3
area: vision
files: [crates/lumap-sources/src/live_input/camera/jpeg_facts.rs, crates/lumap-sources/src/live_input/camera/actioncam.rs]
depends: [rig-check-actioncam-multicam]
added: 2026-12-15
---
The action camera's picture has shown a grey band along its foot. The log now says whether a picture's data covers all of it (jpeg_facts counts its blocks). If the rig check finds the pictures are cut short, the missing rows are still handed to scans and vision as if the camera saw grey there. Done: a frame from a cut-short JPEG carries how many rows are real, scans take the rest as not seen, and the card says how much of the picture is missing.
