---
id: cues-remember-each-lamp
title: A cue remembers each lamp's own colour and brightness
status: open
priority: 3
area: game
files: [crates/lumap-core/src/cues.rs, crates/lumap-core/src/project/params.rs, crates/lumap-core/src/game/lamps.rs]
depends: []
added: 2026-12-15
---
A cue keeps the room's light (/lightbar/r, g, b and brightness, cues.rs snapshot) but nothing of a
lamp with a colour of its own (/game/lamp/<number>/rgb, /brightness, /follow). So a cue that turns
the room red leaves the blue lamp on the shelf blue, and a show cannot fade one lamp.

Wanted: the snapshot takes every lamp's colour, whether it follows the room, and its brightness; a
crossfade moves them as it moves the light bar; a cue made before a lamp was added leaves that
lamp alone. Where a lamp stands, and which controller it is, never belong to a cue.

Done when a test fades one lamp from blue to red while another follows the room, and an old show's
cues load and play as before.

Added 2026-12-22 (to-do review).

Where it lives: the snapshot is `capture` in `crates/lumap-core/src/cues.rs` (it lists
`/lightbar/r`, `g`, `b` and `/lightbar/brightness` from `project.game.lightbar`). A lamp's
values are read and written as `/game/lamp/<n>/...` in `crates/lumap-core/src/game/lamps.rs`
(the two pairs of "Reads" and "Writes" functions). The cue is stored from Perform with
"Keep this look as a new cue" (`crates/lumap-app/src/editor/panels/steps/storyboard.rs`); the lamp cards are
`panels/steps/lamp_ui.rs` and `lamp_menu.rs`.

Done looks like, added: the core test in `crates/lumap-core/src/cues/tests.rs` fades one lamp
while another follows the room; a session test stores the cue through the editor's own store
edit and runs GO (not a snapshot built by hand); a literal old show file with cues and no lamp
values loads and plays as before (optional keys, so no schema bump); a UI test in
`crates/lumap-app/src/editor/ui_tests/lamp_tests.rs` sets a lamp's colour, presses "Keep this look as a new cue",
changes the lamp, presses GO and finds the first colour back.

UI/UX: there is no new button. What changes is what "Keep this look as a new cue" keeps, so
say it where the cue tells what it holds (the cue's hover text or row in `storyboard.rs`): "Also
keeps 2 lamps". A lamp taken away after the cue was made is skipped with no message; a lamp
whose controller is off keeps the cue's value and takes it when it comes back. Updating a cue
stays one undo step. During a show the lamps fade with GO in the cue's own time, and blackout
does to lamps exactly what it does today (check and write it in the test). The phone remote
needs nothing new. Experts: the addresses are the existing `/game/lamp/<n>/rgb`, `/brightness`
and `/follow`; `docs/reference/osc.md` is generated, so check it still lists them. Guide:
`docs/perform/cues.md` ("what a cue holds") and `docs/ambient/controller-lamps.md`; a
`CHANGELOG.md` line.

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, w4/cues-remember-each-lamp): Written 2026-12-22, not built or run: see docs/plans/untested/cues-remember-each-lamp.md. It changes what a cue saves: read and build before it lands.
