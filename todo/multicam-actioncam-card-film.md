---
id: multicam-actioncam-card-film
title: Fetch the action camera's own 1080p film of a take from its card
status: open
priority: 3
area: record
files: [crates/lumap-app/src/editor/record/app.rs]
depends: [multicam-actioncam-backend, multicam-record-angles]
added: 2026-12-08
---
The card records 1080p30 while live is 640x360. After a show (reading the card ends live view) offer to copy the take's clip (Sightline's card protocol) and align it by the flash code. See docs/plans/multi-camera.md.
