---
id: screens-card-for-several
title: One card for all screens: arrange them, know which can be read, find a lost window
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/outliner.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-session/src/scan/text_bands.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-core/src/project/source_def.rs, docs/design/focus-map.md, docs/plans/screens-on-surfaces.md]
depends: [screens-behind-the-picture]
added: 2026-12-15
---
With two or three screens the person needs one place for them. The sketch is in
docs/plans/screens-on-surfaces.md, "What the person sees". A card *Screens* in Design, shown once a
screen exists.

What to build:
- The canvas, small, with every screen's name on its surface. Drag a name to another surface: the
  target is outlined before you let go, and two screens swap. One undo step.
- A line for each: name, on or off, where, what it is good for, its state, **Cover**, **Take off**.
- **Good for text**, **Large text only** or **Films and pictures only**, from the surface's size in
  projector pixels and the scan's blur (`text_bands.rs` has the reading). A capital letter needs
  0.007 of the viewing distance and at least three times the blur (the second is a guess: try it on
  the wall). Distance: the seat if the room has one, else 2.5 m, and the card says which. The size
  of a pixel on the wall comes from the scan; with none, say "Scan to know" and give no verdict.
- **Fit the window to the surface** asks Windows (SetWindowPos in the helper) for a window shaped
  like the surface, no larger than the surface's own pixels. For "Large text only" it suggests the
  program's own zoom ("press Ctrl and + twice"). A program may refuse a small size (browsers stop
  near 500 pixels, a guess): use what it gave and say so.
- **Bring it here** moves a window to the middle of the laptop's display, opened and in front.
  **Bring everything back** does it for every window that lies on no display, on a projector's
  display or on an extra screen. It works with no show open.
- When the helper sees a window wholly covered: "Covered by another window: a browser may stand
  still", with **Keep it going**: lumap parks it on the projector's display, behind the picture. For
  that the projector window must let clicks through (`ViewportCommand::MousePassthrough(true)`),
  because Chromium does not count click-through windows as covering (read in its source,
  ui/gfx/win/hwnd_util.cc). It already stays on top.

Edges:
- A full-screen game or a program run as administrator cannot be moved: say so.
- The window is larger than the projector's display: shrink it, remember its old place, and put it
  back on **Take off**.
- The projector window closes: the parked windows come back to the laptop first.
- lumap crashed with windows parked: at the next start offer **Bring everything back**.
- Corners are dragged on the wall: that needs the clicks, so click-through is off while it lasts.

Tests: the verdict for five sizes and blurs; swapping; parked windows return on close and after a
crash (fake helper).

Done when: three screens can be placed and swapped without opening another panel.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- Today's picker: `crates/lumap-app/src/editor/panels/steps/screens_picker.rs` (*Take off* exists; tests at the end of the file). *Cover* is a go-live row in `crates/lumap-session/src/state/live_checks.rs`. The capture and the windows helper: `crates/lumap-sources/src/live_input/screens/`. Windows coming back: `crates/lumap-app/src/editor/windows_back_ui.rs` (tests `ui_tests/windows_back_tests.rs`).
- The reading for text: `crates/lumap-session/src/scan/text_bands.rs`. The seat: tool-where-you-sit.
- `MousePassthrough`: not found by grep in the crates; it is new, and it changes the projector window, which is show-critical.
- Platform code (SetWindowPos and the like) may only live in `lumap-sources::live_input` (CLAUDE.md, "Platforms").

## UI/UX (beyond what the task already words)

- Where: Design, a card *Screens*, shown once one screen exists; before that the Library's screen tile is the way in. The command palette finds it by "screens".
- Every line's controls have unique accessible names with the screen's name in them ("Cover Chrome", "Take off Chrome"); the verdict is words, never colour alone. Dragging a name to another surface has a keyboard way: a *Move to...* menu on the line with the surfaces by name.
- The verdict line gives the reason and the number: "Large text only: letters under 4 cm will blur from the sofa (2.5 m)."
- *Take off* asks nothing and is undone by Undo. *Bring everything back* asks nothing; it moves windows, it closes none.
- Failures with a next step: "This program cannot be moved (it is full screen or runs as administrator). Leave full screen, then try again."; "The browser will not go smaller than this: using 500 x 400."
- Live show: the card is editor UI and never on the projector. Click-through on the projector window must never let a click reach the desktop during a show unless a screen was parked there on purpose; blackout and *Cover* work with click-through on. This part needs a reviewer who did not write it (show mode).
- Phone remote: *Cover* for each screen, if the host page has cover today; say what was found.
- Guide: `docs/design/screens.md`. `docs/terms.json`: "Screens", "Cover", "parked". CHANGELOG under Added.

## Split when taken

Too much for one change. In order: (1) the card with the lines, on or off, *Cover*, *Take off*, and swapping by drag or menu; (2) the verdict for text from size, blur and seat; (3) *Fit the window to the surface*, *Bring it here*, *Bring everything back* (the helper); (4) *Keep it going*: parking behind the picture with click-through, and the crash recovery.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/focus-map.md` -- already named in task; update behavior and examples to match final code.
  - `docs/plans/screens-on-surfaces.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-card-for-several.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs screens-behind-the-picture; added to depends.
