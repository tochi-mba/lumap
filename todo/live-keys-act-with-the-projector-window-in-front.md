---
id: live-keys-act-with-the-projector-window-in-front
title: Live keys: every key of the live table acts whichever lumap window has the keyboard
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/live_keys.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/blackout_key.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/wall_sim.rs, crates/lumap-app/src/editor/ui_tests/live_safety_tests.rs, crates/lumap-app/src/editor/ui_tests/show_tests/live_keys.rs, docs/reference/shortcuts.md]
depends: []
added: 2026-12-22
---
Found by the second reading of `keys-that-act-in-a-live-show` (2026-12-22), from the code, not run. In a live show with a projector window in front, `M`, `R`, `A`, `E`, `?`, `Ctrl+Z`, `Ctrl+S` and `Ctrl+Shift+M` do nothing. On a computer with one screen, or after a click on the projector's picture, the person presses M or R and nothing happens, without a word.

Why: a key goes to the window that has the keyboard. The editor's window reads them all in `read_keys` (`shortcuts.rs`). The projector windows (`outputs.rs`, the `ui.input_mut` in `show_output_windows`) read only Escape, Space through `projector_go`, a game's keys and Ctrl+Shift+D. The Practice wall's own window (`wall_sim.rs`) reads only `B`.

How `B` manages it: `blackout_key::heed(ctx, editor, now)` is called in every window that is drawn, takes the key from that window's input and acts on the `Editor` at once. What it remembers of the key (held, repeated, let go in another window) is kept in egui's shared data, so one press counts once over all windows. The other keys must go the same way: one reader made from `LIVE_KEYS`, called in each window, one memory of what is held. No second list of keys. What needs more than the `Editor` (record, the list of keys, Wall Sim, save) is handed back to the app as a request, as `child_go` is now.

UI/UX:
- The same press does the same thing in every window, and counts once, also when the focus moves while it is held.
- What a key did is said on the laptop's status line, never on the projected wall. The list of keys and Wall Sim open in the editor's window, and nothing is drawn over the show.
- With a built-in game on, its keys stay the game's in the projector window too (`A` is left there today): the notes under the table say which.
- Escape twice and Space keep what they do now. `B` keeps `blackout_key.rs` as it is, with its tests.
- The notes in `live_keys.rs` that say a projector window hears fewer keys go, and `docs/reference/shortcuts.md` with them.

Done: a test goes through every row of `LIVE_KEYS` and presses its key with an output window focused (the way `a_projector_window_in_front_hears_blackout` does it), and again in the Practice wall's window, and finds the same effect as in the editor's window. A new row without that fails. By hand on a one-computer rig: click the projector's picture, press each key.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
