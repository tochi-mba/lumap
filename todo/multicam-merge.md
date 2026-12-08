---
id: multicam-merge
title: Merge cameras in projector space: blind spots, glare, bounced light, best focus
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/trouble.rs, crates/lumap-app/src/editor/scan/surface.rs]
depends: [multicam-scan]
added: 2026-12-08
---
Per projector pixel: reached by any camera, the best camera (confidence and sharpness), and unsure where views disagree by more than about 2 px (light bounced in corners decodes differently from each place). Troubles count only where every camera fails; focus per surface takes the sharpest view. Feeds unreached-areas and troubles-on-surfaces. The scan summary says what each camera added. Done: tests with synthetic views covering each case. See docs/plans/multi-camera.md.
