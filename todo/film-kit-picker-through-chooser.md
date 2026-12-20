---
id: film-kit-picker-through-chooser
title: The film kit's file boxes go through the shared chooser
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/panels/steps/film_kit.rs, crates/lumap-app/src/editor/chooser.rs]
depends: []
added: 2026-12-20
---
panels/steps/film_kit.rs opens rfd boxes on a thread of its own, outside FileDialogs. Frames go on, but it can open a second box beside Open or Save and no test can script it. Route it through LumapApp::choose. Done when a UI test scripts the export and import boxes through FileDialogs and a second box is refused with 'Choose a file in the box'.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; docs/developers/lab.md where the lab is concerned.
