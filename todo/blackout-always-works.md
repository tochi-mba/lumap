---
id: blackout-always-works
title: Show: Blackout and GO work with a dialog open, and a held key does not repeat
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-core/src/project/mod.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Blocker. Blackout (B) and GO do nothing while any dialog is open in a live show, including the Help sheet F1 opens live (shortcuts.rs 347 'if modal_open {' returns before 422 'if k.blackout {'). Held keys repeat: a held B strobes the wall, a held Space runs through the cue list (shortcuts.rs 629, 632; outputs.rs 587; egui's consume_key includes repeats) - also a photosensitivity fault. The GO guard is off by default (lumap-core project/mod.rs 329 'go_guard: 0.0'), so a doubled GO skips a cue. Space in a projector window is GO even while editing. Done: B is read before the modal check in show mode; repeats are ignored for B, Space and Escape; go_guard defaults to 0.3 s for new shows; a UI test presses B with Help open and holds Space.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked): in `crates/lumap-app/src/editor/shortcuts.rs`, `if modal_open {`
(about line 347) returns before `if k.blackout {` (about line 422), which calls
`toggle_blackout`; `go_guard: 0.0` is the default in
`crates/lumap-core/src/project/mod.rs` (about line 329); projector windows read keys in
`crates/lumap-app/src/editor/outputs.rs`. The same switch by other ways in: OSC
`/show/blackout` (`docs/reference/osc.md`), the phone remote, and the top bar's pill. The
keys are listed in `docs/reference/shortcuts.md` (`B`, `Space`, `F10`, Escape twice).

Done looks like, added:
- UI tests in `ui_tests/live_safety_tests.rs`, each pressing real keys: B with the Help
  sheet open in show mode blacks the wall; the same with a confirm box open. Outside show
  mode, B typed into a text box stays a letter and does not black out (test it, so the fix
  does not make typing dangerous).
- Holding B for 2 s (repeated key events) changes blackout once. Holding Space fires one
  GO. Holding Escape counts as one press, so a held key cannot leave show mode.
- A new show has `go_guard` 0.3; an old show file keeps what it has (no migration, test
  with a literal old file).
- Space in a projector window does nothing while not in show mode.
- OSC `/show/blackout 1` and the remote's blackout work with a dialog open too (they do
  not go through the key path; one test each proves it stays so).

UI/UX:
- The rule a person can rely on: in a live show, B always turns the wall black and B again
  brings it back, whatever is on the laptop's screen. Say exactly that in
  `docs/perform/go-live.md` and `docs/perform/when-something-fails.md`.
- When blackout is on, the laptop says so in words (the pill reads BLACKOUT) and how to end
  it ("Press B to bring the light back"), not by colour alone.
- A dialog that was open stays open under it; blackout does not close or answer it.
- The GO guard: a second GO inside 0.3 s is ignored and the status line says "GO ignored:
  pressed twice" once, so the operator knows it was not lost. An expert sets the guard, or
  0 for none, where it is today in Perform; say the default in `docs/perform/cues.md`.
- Photosensitivity: a held or bouncing key must never strobe the wall. The test above is
  the proof; say so in the changelog.
- Nothing of the editor reaches the projector in any of this.
- Docs: `docs/reference/shortcuts.md`, `docs/perform/go-live.md`, `docs/perform/cues.md`;
  CHANGELOG under Fixed, first line.

Size: one change. A reviewer who did not write it reads it and its tests: it is show mode.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a1df391ffb497ee8b): Written 2026-12-22, never compiled or tested (the test run was stopped): see docs/plans/untested/blackout-always-works.md. Must be built, tested and reviewed by a second agent before it lands. The Escape and C half of keys-dead-c-and-sheets-that-eat-escape is in it; Enter, first focus, focus on close, Tab inside a sheet and announcing its title are not written.
