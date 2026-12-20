---
id: cue-go-ignores-a-button-release
title: GO over OSC does not fire again when the button is let go
status: open
priority: 1
area: control
files: [crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-20
---
/cue/go, /cue/back and /cue/<id>/go fire again on a release (value 0) (control.rs 60-65, 73); pause, resume and record already ignore 0. Ignore as_bool() == Some(false) there and say so in docs/reference/osc.md. Also: a MIDI Learn left armed eats the first controller press of the show (control.rs 358-371): clear midi_learn when show mode starts.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
