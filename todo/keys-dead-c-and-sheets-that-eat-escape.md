---
id: keys-dead-c-and-sheets-that-eat-escape
title: Keys: C does what the status bar says, and seven sheets take Escape before the show does
status: open
priority: 1
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. 'C' is advertised in editor/panels/status_bar.rs 262 (("C", "Keep look")) and shell.rs 131 ('Store cues (C)') but no Key::C is read anywhere. handle_shortcuts (editor/frame.rs 776) consumes Escape at shortcuts.rs 628 before seven sheets are drawn, so Escape never reaches them and B, Space, Delete, R, M act on the show behind: confirm-delete, newer file, earlier versions, unused scans, film kit export and import, smart-home asks - they are outside ActiveModal. Confirm with a test through LumapApp::frame. See blackout-always-works for the other half. Done: C keeps the look or the hint goes; every sheet is an ActiveModal, Escape closes the top one, edit keys are held while one is open (Blackout still works live); a test per sheet.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Checked:** `("C", "Keep look")` is in crates/lumap-app/src/editor/panels/status_bar.rs (line 262) and "Store cues (C)" in panels/shell.rs (line 131); no `Key::C` was found by grep in crates/lumap-app/src/editor/. `ActiveModal` is in crates/lumap-app/src/editor/shortcuts.rs (line 9: `Recovery`, `PendingChanges`, `LiveClose` and more). The live keys are pinned by `live_space_b_a_m_r_ctrl_s_help_wall_sim_and_escape_act_every_other_key_changes_nothing_part_1` to `_part_4` in crates/lumap-app/src/editor/ui_tests/show_tests/live_keys.rs.

**In plain words:**
1. The screen tells people to press C to keep a look as a cue. C does nothing. Make C do it, or take the hint away. Making it work is better: the hint is in two places and in the guide's habit.
2. Seven sheets (confirm delete, a newer file on disk, earlier versions, unused scans, film kit export and import, the smart-home ask) do not count as "a sheet is open". So Escape leaves the show instead of closing the sheet, and B, Space, Delete, R and M act on the show hidden behind the sheet. A person who presses Delete to answer "delete?" can delete something else.

**UI/UX:**
- C: stores a cue of what is on the wall, exactly what the button `Keep this look as a new cue` does (panels/steps/show.rs line 383), with the same message and one undo step. C does nothing in a text field and nothing while a sheet is open.
- Every sheet: Escape closes the top sheet only and does what its Cancel does. Enter does the default button, which is never the destructive one. Focus starts on the safe button and goes back where it was when the sheet closes.
- While a sheet is open, edit and show keys are held (Space, Delete, R, M, A, C). Blackout (B) still works in a live show, sheet or not: the wall must always be able to go dark.
- A sheet is announced to a screen reader with its title, and Tab stays inside it.
- docs/reference/shortcuts.md gets C and a line "While a question is open, only its own keys and Blackout work".

**Done looks like:** one test per sheet through `LumapApp::frame`: open it, press Escape, the sheet is gone and the show is still open; open it, press Delete and Space, nothing behind changed; in a live show press B with a sheet open, the wall is black. A test presses C and finds the new cue; the same in a text field types a "c". CHANGELOG.md, under fixes. A reviewer who did not write it (show mode).

**Split when taken:** 1. C. 2. The seven sheets as `ActiveModal`, with the tests. Do it together with todo/blackout-always-works.md or agree who goes first: both change shortcuts.rs.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a1df391ffb497ee8b): Written 2026-12-22, never compiled or tested (the test run was stopped): see docs/plans/untested/blackout-always-works.md. Must be built, tested and reviewed by a second agent before it lands. The Escape and C half of keys-dead-c-and-sheets-that-eat-escape is in it; Enter, first focus, focus on close, Tab inside a sheet and announcing its title are not written.
