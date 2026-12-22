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

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): `crates/lumap-app/src/editor/panels/steps/film_kit.rs` calls
`rfd::FileDialog::new().pick_folder()` and a second `rfd::FileDialog::new()` itself;
`crates/lumap-app/src/editor/chooser.rs` has `LumapApp::choose` over the `FileDialogs` trait (in `panels/`), which
tests script.

UI/UX: nothing new to see when it works. What changes for a person: with one file box open,
pressing the film kit's button again does not open a second box behind the first; the status
line says "Choose a file in the box" (the words the app already uses: check `chooser.rs`).
Cancel in the box changes nothing and says nothing. The buttons keep their labels and
accessible names.

Done looks like: as the task says, in `crates/lumap-app/src/editor/ui_tests/` (a new `film_kit_tests.rs` or beside
`record_tests.rs`): the export folder and the import file are answered by the scripted
`FileDialogs`, the kit is written to the temp folder, and a second press while the first
box is open is refused with the sentence. No `rfd::` is left in `film_kit.rs` (a grep in the
test or in `xtask`).

Size: one change.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; docs/developers/lab.md where the lab is concerned.

Note (2026-12-22, worktree-agent-a049f6ad822822bed): Written 2026-12-22, not built or run: see docs/plans/untested/film-kit-picker-through-chooser.md. macOS boxes no longer hold the frame either.
