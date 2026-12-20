---
id: output-off-is-dark-in-the-show
title: An output switched off is dark during the show
status: open
priority: 1
area: render
files: [crates/lumap-app/src/editor/outputs.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (render). /output/<id>/enabled does nothing during a show though docs/reference/osc.md, cue snapshots and the menu hover say it darkens the projector; it is read only at session state/session.rs 180-186. Paint black and skip the scene when show_mode and the output is off. Also warn on the status bar and at go live when the adapter is a CPU one (lumap-render gpu_context.rs 100-106, app flight.rs 124-137).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
