---
id: danger-looks-like-danger-and-one-live-colour
title: Theme: the check that a deleting button looks like one, toast time, and the wording left over
status: open
priority: 2
area: ui
files: [xtask/src/screen_words.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-session/src/state/session.rs, docs/STYLE.md]
depends: []
added: 2026-12-22
---
The colour rule is written: signal and live are the only colours, a deleting button on a card or
panel is a `danger_button`, and a notice, warning or failure carries an icon and a description
("Done", "Careful", "Could not"). It is not proved yet: see
`docs/plans/untested/danger-looks-like-danger-and-one-live-colour.md`. What is left, from the audit
of 2026-12-22, in this order:

1. **The check.** `cargo xtask ci` fails when a button whose label starts with Delete, Remove, Clear
   or Forget is not made with `theme::danger`, `danger_button` or `danger_button_small`; its own test
   has a made-up `ui.button("Delete x")` that fails. It goes beside `xtask/src/screen_words.rs` and
   `docs_labels.rs`. It needs a list of what is left plain on purpose: *Clear search*, *Clear
   selection*, *Clear speech*, and the plain rows of right-click menus (some menus colour the
   deleting row in live, some do not: make them the same first).
2. **Toast time.** A toast stays 4 s plus about 1 s for every 12 words, and stays while the pointer
   is on it. It is `TOAST_LIFE` in `crates/lumap-app/src/editor/panels/shell_chrome.rs`.
3. **Live where nothing is removed or stopped.** Marks painted on a picture still use it for "bad":
   the aim outline and its arrows (`panels/scan/adjust.rs`, `spots.rs`), the parts a scan did not
   reach (`done.rs`), `focus_view.rs`, `looks_wrong_draw.rs`, the canvas tags *Shadows* and
   *AI zones*. Shapes on a photo need a second way to tell them apart before the colour goes.
4. **`surface_accents`** in `theme.rs`: six hues that tell projectors apart on the canvas and mean
   nothing else. Kept. The owner may want numbers or line styles instead.
5. **One verb each**, as `docs/STYLE.md` now says: Delete, Remove, Clear, Forget. Labels were not
   changed. Add the four to `one-word-for-one-thing`.
6. **One ellipsis form**: `...` and the one-character ellipsis are mixed 77 to 65.
7. **Errors with no next step** (with `errors-say-the-next-step` for the lab's side): "autosave
   failed: {e}" and "cannot recover: {e}" in `crates/lumap-session/src/state/session.rs`, and seven
   more. "Could not save a safety copy: the disk is full. Free some space, then press Ctrl+S.", with
   the technical reason in brackets and in the log. 24 of 220 status lines start lowercase.
8. **Names** not in `one-word-for-one-thing`: surface/Layers/screen/wall, "screen" meaning five
   things, show/project/room, look/scene/effect/generator, "put back" meaning three things, and the
   old workspace names "Map" and "Set up" in messages (`panels/steps/screens_picker.rs`).
9. **Pictures**: rerun the ignored `render_doc_screenshots` test and commit them.

The audit's glyph "in no font shipped" in `panels/assistant.rs` is not there any more: every
character in that file, and in the whole of `crates/lumap-app/src`, is in Inter or egui's own fonts.
Nothing here may change what *Blackout* or *End blackout* does. Accessible names stay as they are.

## Docs & ADRs to update

- `docs/STYLE.md` has the colour rule and the four verbs; `docs/terms.json` and
  `docs/ordinary-names.txt` when a label changes; `cargo xtask docs` after it.
- `docs/images/` for the pictures. No ADR.

Note (2026-12-22, worktree-agent-a980bf868f8c29b79): Written 2026-12-22, not built or run: see docs/plans/untested/danger-looks-like-danger-and-one-live-colour.md
