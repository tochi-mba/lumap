---
id: focus-you-can-see-and-menus-without-a-mouse
title: Keyboard: a More button for the menus that still need a right-click, Shift+F10, clearer borders and no text under 12 pt
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/theme/focus.rs, crates/lumap-app/src/theme/switches.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/steps/storyboard.rs]
depends: []
added: 2026-12-22
---
From the audit of 2026-12-22 (words and accessibility). Written first, and still to be proved
(docs/plans/untested/focus-you-can-see-and-menus-without-a-mouse.md): the focus ring on every
widget (`theme/focus.rs`), the menu key for every right-click menu, Alt+Up and Alt+Down on a cue,
the "..." of a cue in both views of Perform, and the canvas with a name and its handles under Tab.

What is left, each a change of its own:

1. "More" buttons. These menus open with a right-click or the menu key only, with nothing on
   screen that says so: the parameter menus (`param_menu.rs`, `param_menu/colour.rs`), scan spots
   and the finished scan's picture (`scan/spots.rs`, `scan/done.rs`), the empty cue list, songs
   (`soundtrack.rs`), the setlist (`playlist.rs`), MIDI rows (`midi.rs`), camera zones
   (`watch.rs`), rules (`rule_menu.rs`), lamps (`lamp_menu.rs`), the controller card
   (`controller_menu.rs`), the companion (`companion_menu.rs`), masks and pins
   (`mask_pin_menu.rs`), projector and camera cards (`rig_menus.rs`), ambient pieces
   (`ambient/piece_menu.rs`), the canvas, the stage and Wall Sim. Use `theme::more`, named "More
   for <thing>", with the same items. Some already have a button of another kind beside them:
   look before adding one. Done: a test walks every place with a menu and finds the button.
2. Shift+F10 as the second menu key. `F10` is read in `shortcuts.rs`, where an extra Shift is
   ignored, so Shift+F10 with nothing focused opens the check before going live. That has to be
   told apart there first; then `theme/focus.rs` takes Shift+F10 where it takes `Key::Menu`.
3. The menu key for a chosen canvas handle. Choosing a handle takes the keyboard from the
   canvas, so the key opens nothing then; it should open that corner's own menu.
4. Borders and small text. `LINE` is 1.36 to 1 against the panel and has to reach 3 to 1 where it
   is the edge of a control (a hairline between sections need not); eighteen painted labels are 9
   to 10.5 pt and have to be 12. Both change every screenshot: rerun the ignored
   `render_doc_screenshots` test and commit the pictures. A test for each beside `theme/tests.rs`.
5. `handle_keyboard_nav` in `storyboard.rs` never does anything, read from the code: it gives up
   whenever something has the keyboard, and then asks for a card that has it, by an id no card
   has. Mend it (Up and Down go from card to card, Enter plays) or take it out.

Colours: Signal and live only (D8). The ring is in the text colour.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a04eb599aefed3a1e): Written 2026-12-22, not built or run: see docs/plans/untested/focus-you-can-see-and-menus-without-a-mouse.md
