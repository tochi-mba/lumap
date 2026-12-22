---
id: after-first-light-tomorrow
title: After first light: the Kept page says how to see it again tomorrow, and a reopened show lights the wall
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/first_light/words.rs, crates/lumap-app/src/editor/panels/output_pill.rs, crates/lumap-app/src/editor/panels/dialogs_io.rs, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The Kept page's one bright button opens the full editor and never says the wall plays only while lumap is open, or how to get it back tomorrow (words.rs 247-250). A show opened from Recent shows appears to leave the wall dark (from the call sites of open_placed_outputs; confirm), and the switch is 'Output: Off' under 'Output & Wall Routing' (output_pill.rs 49, 272). Save on an untitled show offers show.lumap.toml with no folder (dialogs_io.rs 85, mod.rs 912), unlike first light's own save. 'Go to Rig' on a camera error opens the projector stage (shell_chrome.rs 382); welcome 'Scan my room' scans into the demo or does nothing on an empty show (frame_actions.rs 511); 'Start fresh instead' is forgotten at restart (start.rs 846). Done: Kept has 'Play it on the wall now' and one line on tomorrow; opening a show whose projector is there asks 'Put it on the wall?'; Save offers the show's name in Documents/lumap; each button goes where it says; UI tests.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked): the last page of first light is in
`crates/lumap-app/src/editor/panels/first_light/words.rs` (title "Your wall is alive" or
"Your show is ready", "Saved as ..., in ...", main button *Open my show*, other *Pick
another one*); the switch is "Output: Off" under "Output & Wall Routing" in
`panels/output_pill.rs`; Save offers `show.lumap.toml` in `panels/dialogs_io.rs`;
`open_placed_outputs` is called from `first_light.rs`, `displays.rs` and two fixes
(`looks_wrong.rs`, `param_menu.rs`), not from opening a recent show (confirm by running);
*Go to Rig* is in `panels/shell_chrome.rs`; *Scan my room* and *Start fresh instead* are in
`panels/start.rs`; first light's own save place is `crates/lumap-session/src/first_light/
name.rs` ("Documents, lumap").

Done looks like, added (each a UI test in `ui_tests/first_light_tests.rs` or
`start_page_tests.rs`, driven by the buttons' names):
- The last page has *Play it on the wall now* and the line about tomorrow.
- Opening a recent show with its projector plugged in asks *Put it on the wall?*; *Yes*
  opens the projector's window, *Not now* does not, and the answer is not asked again for
  that show in this sitting.
- Save on an untitled show offers the show's name in Documents/lumap.
- *Go to Rig* on a camera error lands on the Camera card; *Scan my room* on an empty show
  first asks for a projector instead of doing nothing; *Start fresh instead* is still chosen
  after a restart.

UI/UX:
- Words for the last page, plain: "Your wall is alive. It plays while lumap is open. To see
  it again tomorrow: open lumap and press *Birthday* under Recent shows." Buttons: *Play it
  on the wall now* (the bright one), *Change things* (opens the editor), *Pick another one*.
- *Put it on the wall?* is a small card, not a blocking box: *Yes, light the wall* and *Not
  now*. With no projector found it says "No projector is plugged in" and offers *Look
  again*; it never lights the laptop's own screen by mistake.
- "Output: Off" and "Output & Wall Routing" are engineer's words. Keep them for experts in
  the popover, and give the pill a plain reading: "Wall: off" / "Wall: on", with the display
  name in the hover text. Change `docs/terms.json` with it.
- Nothing here may open a projector window during a live show by itself, and Blackout keeps
  working while any of these cards is up.
- Keyboard: every new button is reached by Tab and named; the card's answer is also in the
  command palette (Ctrl+K: "Put it on the wall").
- Docs: `docs/get-started/first-light.md`, `docs/get-started/files.md`,
  `docs/get-started/top-bar.md`; CHANGELOG.

Split when taken (six faults, three changes): 1. the last page's words and *Play it on the
wall now*, and Save's name and folder; 2. a reopened show offers the wall, and the pill's
plain words; 3. the three buttons that go to the wrong place.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
