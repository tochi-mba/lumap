---
id: output-off-at-go-live-can-come-on
title: A projector that is off when the show starts can be switched on during it
status: open
priority: 2
area: app
files: [crates/lumap-session/src/state/session.rs]
depends: []
added: 2026-12-21
---
enter_show_mode (session.rs about 187) opens a window only for an output that is enabled at that moment, so a cue or OSC /output/<id>/enabled true during the show lights nothing. Since 2026-12-21 an output switched off during the show keeps its window and paints black; do the same from the start (open every output's window, dark when off), or say plainly before going live that an off projector stays off for the whole show.

## Docs & ADRs to update

- docs/perform/go-live.md; CHANGELOG.md.
