---
id: editor-what-a-mapper-expects
title: Editor: typed positions, real align and distribute, drawn masks, blends in percent
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/surface_precise.rs, crates/lumap-app/src/editor/panels/steps/surface_masks.rs, crates/lumap-app/src/editor/panels/steps/setup_blend.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. What someone from MadMapper or Resolume misses: typed X/Y for the active handle, numeric move/scale/rotate, align and distribute, drawn or curved masks, a mask for a whole projector, blend black level, blend widths in percent or pixels (they are raw 0-0.5 fractions). Every frame clones all shapes per view. Split when taken; each is one change.

Added 2026-12-22 (to-do review).

Where it lives (seen by listing and grep): typed values are `crates/lumap-app/src/editor/panels/steps/surface_precise.rs`;
align is the `AlignOp` list in `panels/steps/map_inspector.rs` and `map_actions.rs`; masks
are `panels/steps/surface_masks.rs` and `mask_pin_menu.rs`; blending is
`panels/steps/setup_blend.rs` with the maths in `crates/lumap-core/src/blend.rs`; the per-frame
clone of shapes is in the canvas code (`crates/lumap-app/src/editor/canvas.rs`, `handles.rs`): measure it before
changing it.

UI/UX for each part: the control sits where a mapper looks for it (the surface's card in
Design for positions and masks, the projector's card in Rig for blends), is named in the
words MadMapper and Resolume users search for ("X", "Y", "Rotate", "Scale", "Align left",
"Distribute evenly", "Black level", "Blend width") with a plain hover line for everyone else,
shows units (px, %, degrees) and takes typed numbers and the arrow keys. Each new value has
a parameter address so OSC, MIDI, cues and undo work. A blend width typed past what the
overlap allows is clamped and says so.
UI/UX rules for the editor tasks: every new control has an accessible name, a hover line in plain words and a key where it fits; a refused action says why in the status line with the next step; every edit is one undo step whose label is words ("Move Left wall"), not an address; nothing here changes what is on the projector during a show beyond the edit itself. New keys go in the shortcut list the guide page is made from (`docs/reference/shortcuts.md` is generated) and in `docs/design/canvas.md`; a `CHANGELOG.md` line each.

Split when taken (the task says each is one change; in this order of use):
1. Typed X and Y for the active handle.
2. Blend widths shown in percent or pixels (the stored 0 to 0.5 fraction stays).
3. Numeric move, scale and rotate for a surface.
4. Align and distribute for several surfaces.
5. Blend black level (changes the oracle and the shader together; needs a reviewer).
6. A mask for a whole projector.
7. Drawn or curved masks.
8. The per-frame clone of all shapes (no UI: nothing a person sees changes but the frame
   time; measure with `pace.rs` before and after).
Each needs a UI test that types or clicks the control and reads the surface back.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
