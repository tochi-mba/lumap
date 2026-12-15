---
id: controls-shared-pieces
title: Five shared pieces every button needs: a toggle that looks like one, short names, problems that stay, a preview, states that can be heard
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/theme/primitives.rs, crates/lumap-app/src/editor/panels/widgets.rs, crates/lumap-app/src/editor/ghost_overlay.rs, crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-session/src/state/mod.rs]
depends: []
added: 2026-12-15
---
What I saw: the same five faults on nearly every card, each because the easy call in egui is the wrong
one. Fix them once here; the other `controls-*` tasks then only change calls.

1. **`widgets::toggle(ui, &mut on, text)` and `widgets::choice(ui, chosen, text)`.** `selectable_label`,
   `toggle_value` and `Button::selectable` draw no frame while off, so "Snap", "Test Card", "Look through
   it" read as plain text. 200 calls; 125 are rows of a drop-down and are right; **74 stand on a panel, in
   about 40 files**. Draw `Button::new(text).selected(on)` (framed in both states) with a small tick or
   filled dot before the text while on, the same width on and off, 24 points high at least, and
   `WidgetInfo::selected` so a screen reader hears on or off. `choice` is the same for one of several.
   A `toggle` keeps its name; a button whose words say the next press is a plain button, never selected.
2. **`widgets::named(response, full_name)`.** Show the short word, speak the long one: "Rename" to the eye,
   "Rename Sofa camera" to a screen reader and to the tests. It exists four times already: `named`
   (steps/ambient/inspector.rs:25), `named_button` (steps/ambient/pieces.rs:150 and steps/pad_card.rs:119),
   `named_tick` (steps/pad_more.rs:187). One function, taking any `Response`, role and state kept; the
   full name must begin with the visible word (WCAG 2.5.3, voice control). The copies go in the tasks that
   own those files.
3. **`Editor::problem(text)`.** About 30 refusals are written to `editor.status`, the grey line that goes
   after 4 seconds (`TOAST_LIFE`, shell_chrome.rs:244) and looks like "Saved". `problem` goes to the red
   message that waits (`state.error`); frame_actions.rs hands it over once a frame. `status` stays for
   good news.
4. **A press preview.** `canvas.preview: Option<PressPreview { output, outline, words }>`, set by whatever
   control is hovered **or has keyboard focus**, cleared at the start of each frame, drawn by the code that
   already draws the assistant's ghosts (ghost_overlay.rs). The worker on `room-parts` builds a preview for
   the "Put light here" list: if it is merged, use and widen that one. On the wall only behind a flag that
   the caller sets, never in show mode.
5. **States that can be heard.** `SectionCollapsingHeader` (primitives.rs:417): the whole title folds, not
   only the 16-point arrow; its name is the title, with expanded or collapsed. `ListItem` (:272) and
   `workspace_tab` (:483): selected. `icon_button`: a 24-point target round a 16-point picture.

Done when: each has a unit test on its accesskit node (name, toggled, expanded), a toggle's rectangle is
the same on and off, and nothing in widgets.rs or primitives.rs uses the frameless calls.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
