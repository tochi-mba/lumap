---
id: show-av-sync-osc-address
title: The sound and picture sync mode can be set from OSC, MIDI and the phone
status: open
priority: 3
area: remote
files: [crates/lumap-session/src/state/av_sync.rs, crates/lumap-core/src/project/params.rs]
depends: []
added: 2026-12-20
---
Audio and video sync (Music card) lives in project.extra and has no parameter address, so a controller cannot switch to 'Never pause audio (live DJ)' during a show. Decide whether it is meant to be changed live; if so give it an address in get_param and apply_patch (the crossfade has none either, /music/outside has one). Done when the address reads and sets the mode in a test and docs/reference/osc.md lists it.

## Docs & ADRs to update

- docs/perform/cues.md or docs/perform/music.md where a person would notice; docs/terms.json for new names; CHANGELOG.md.
