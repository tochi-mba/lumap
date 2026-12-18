---
id: screens-card-for-several
title: One card for all screens: arrange them, know which can be read, find a lost window
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/outliner.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-session/src/scan/text_bands.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-core/src/project/source_def.rs, docs/design/focus-map.md, docs/plans/screens-on-surfaces.md]
depends: []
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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
