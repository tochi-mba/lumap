---
id: danger-looks-like-danger-and-one-live-colour
title: Theme: destructive buttons look destructive, LIVE and DANGER are told apart or made one
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/theme/primitives.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/panels/assistant.rs, crates/lumap-session/src/state/session.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. Fifteen destructive buttons are plain (for example 'Delete selected', steps/map_inspector.rs 471) while 'Pause the lab' and 'Stop game' are styled danger; five verbs for removing things; two 'Blackout' and two 'Go live' buttons in Perform. LIVE and DANGER are used for the same things (End blackout is DANGER in shell.rs 328 and LIVE in steps/bus.rs 210) and are 1.49:1 apart; theme::notice shows success and failure by edge colour only; CLAUDE.md says one accent plus live while theme.rs also has WARNING, DANGER and INFO - decide and make the two agree. The glyph in editor/panels/assistant.rs 245 is in no font shipped and prints as a box; '...' and the one-character ellipsis are mixed 77 to 65. Errors with no next step beyond what errors-say-the-next-step covers: 'autosave failed: {e}' and 'cannot recover: {e}' (lumap-session state/session.rs 315, 598) and seven more; 24 of 220 status lines start lowercase; toasts last 4 s whatever their length. Names not in one-word-for-one-thing: surface/Layers/screen/wall, 'screen' meaning five things, show/project/room, look/scene/effect/generator, 'put back' meaning three things, old workspace names 'Map' and 'Set up' in messages (steps/screens_picker.rs 510). Done: an xtask check that a button whose label starts with Delete/Remove/Clear/Forget is a danger_button; notices carry an icon or a word; toast time follows length; split the wording part when taken.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): the colours are `LIVE`, `WARNING`, `DANGER`, `DANGER_FG` and
`INFO` in `crates/lumap-app/src/theme.rs`; `notice` and `danger_button` are in
`crates/lumap-app/src/theme/primitives.rs`; "Delete selected" is a plain `small_button` in
`crates/lumap-app/src/editor/panels/steps/map_inspector.rs`; `END_BLACKOUT` ("End blackout") is in
`crates/lumap-app/src/editor/panels/shell.rs` and drawn again in `panels/steps/bus.rs`; "autosave failed: {e}" and
"cannot recover: {e}" are in `crates/lumap-session/src/state/session.rs`. The existing xtask checks to sit beside
are `xtask/src/screen_words.rs` and `docs_labels.rs`. How long a toast stays was not found by
grep for "toast" in `state/mod.rs` or `panels/status_bar.rs`: look for where the status line
is timed.

UI/UX (this whole task is one):
- One rule a person can learn: red means "this removes something or stops the show". A button
  that deletes is a `danger_button` everywhere, with one verb: "Delete" for things in the show,
  "Remove" for taking something off a list without deleting it, "Clear" for emptying, "Forget"
  for something lumap remembered. Write the four in `docs/STYLE.md` and `one-word-for-one-thing`.
- LIVE against DANGER is the owner's choice (see below). Whichever is kept, a notice never
  tells good from bad by its edge colour alone: it carries a word or an icon ("Done", "Could
  not", "Careful").
- A toast stays 4 s plus about 1 s for every 12 words, and stays while the pointer is on it.
- Every error names the next step: "Could not save a safety copy: the disk is full. Free some
  space, then press Ctrl+S." in place of "autosave failed: ...". The technical reason follows in
  brackets for the expert and goes to the log.
- Nothing here may change what blackout or "End blackout" does, only how it is coloured; a UI
  test presses both.
- Accessible names do not change when a button becomes a danger button (tests click by label).
- After the change rerun the ignored `render_doc_screenshots` test and commit the pictures;
  `CHANGELOG.md` gets one line.

Done looks like, added: the xtask check fails on a made-up `ui.button("Delete x")` in its own
test; a UI test (`crates/lumap-app/src/editor/ui_tests/a11y_tests.rs`) finds a word or icon in a success and in a
failure notice; CLAUDE.md's theme bullet and `theme.rs` name the same colours.

Split when taken (the task says to split the wording part; in this order):
1. The decision: LIVE and DANGER made one or told apart, and CLAUDE.md agreeing with
   `theme.rs` about WARNING, DANGER and INFO. Decided (D8): Signal and live stay the only
   colours, as CLAUDE.md says; a warning, a danger and a piece of information are said with words
   and an icon, so `WARNING`, `DANGER` and `INFO` leave `theme.rs` (destructive choices use live).
2. Destructive buttons become `danger_button`, one verb each, with the xtask check.
3. Notices carry a word or icon; toast time follows length; the missing glyph in
   `panels/assistant.rs` is replaced by one the shipped font has; one ellipsis form.
4. Errors with no next step and lowercase status lines (with `errors-say-the-next-step` for
   the lab's side).
5. Names: one word for one thing, and the old workspace names "Map" and "Set up" in messages
   (`panels/steps/screens_picker.rs`); check against `one-word-for-one-thing` first, it may
   already hold this.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D8 decided: Signal and live stay the only colours; warnings and information are said with words and an icon. Split item 1 no longer asks the owner: the theme's WARNING, DANGER and INFO go and CLAUDE.md stays as it is. This to-do owns the colour rule; camera-checked-from-the-show and widgets-are-easy-to-find-and-set cite it.
