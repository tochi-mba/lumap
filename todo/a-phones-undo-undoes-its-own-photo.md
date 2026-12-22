---
id: a-phones-undo-undoes-its-own-photo
title: Take it off again on the phone undoes the photo, never somebody's later edit
status: open
priority: 2
area: control
files: [crates/lumap-control/assets/remote-photo.js,crates/lumap-session/src/state/cast.rs]
depends: []
added: 2026-12-22
---
The phone's Take it off again (POST /api/cast/undo) is lumap's general undo. An edit made at the computer in the five seconds after a photo was sent is undone in its place, and the photo stays. Keep the cast's own id and take back exactly that; when something changed that surface since, say so instead.

## Docs & ADRs to update

docs/interactive/phone-remote.md.
