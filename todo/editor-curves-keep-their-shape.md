---
id: editor-curves-keep-their-shape
title: Editor: Apply patches keeps the curve, and only the handles in use are shown
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/surface_shape.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. 'Apply patches' says it keeps the shape but flattens it on every press (surface_shape.rs 374); the grid steppers do not load the selected curve's size; every tangent handle is always drawn, up to 2401. 'Corners locked by Room View ... scan mesh ... Convert to Quad' (surface_shape.rs 87-95) is jargon. Done: re-gridding resamples the existing surface (a test compares before and after within a pixel), the steppers show the current size, tangents show for the selected point only, and the locked card says it in plain words.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): `crates/lumap-app/src/editor/panels/steps/surface_shape.rs` has the "Apply patches"
button, the label "Corners locked by Room View" and the button "Convert to Quad"; the handles
are drawn in `crates/lumap-app/src/editor/handles_draw.rs`; the mesh is `BezierMesh` in
`crates/lumap-core/src/warp/mod.rs`. Existing tests click these labels:
`crates/lumap-app/src/editor/ui_tests/surface_inspector_tests.rs` ("Apply patches") and `multicam_map_tests.rs`
("Corners locked by Room View", "Convert to Quad"), so change the tests with the words.

UI/UX:
- "Apply patches" keeps the picture where it is: a person who bent a curve and then asks for a
  finer grid sees no jump. The hover line says so: "More or fewer points. The shape stays."
- The two steppers ("Across" and "Down", check the labels in the file) open showing the
  selected curve's size, and "Apply patches" is disabled with the reason "Already this size"
  until they differ.
- Tangent handles show only for the point that is selected; the others are small dots, so a
  16 x 16 mesh can be read. Tab still walks every point.
- The locked card in plain words: "This surface follows the room scan, so its corners cannot
  be dragged." with one button, "Let me move it myself", and a line under it: "It will stop
  following the scan. Ctrl+Z brings that back." Keep the old words as the accessible
  description if tests elsewhere need them, or change those tests.
UI/UX rules for the editor tasks: every new control has an accessible name, a hover line in plain words and a key where it fits; a refused action says why in the status line with the next step; every edit is one undo step whose label is words ("Move Left wall"), not an address; nothing here changes what is on the projector during a show beyond the edit itself. New keys go in the shortcut list the guide page is made from (`docs/reference/shortcuts.md` is generated) and in `docs/design/canvas.md`; a `CHANGELOG.md` line each.

Done looks like, added: a core test resamples a bent mesh from 2 x 2 to 4 x 4 and compares
200 points before and after within one pixel; the UI test presses "Apply patches" twice and
renders the surface before and after; a UI test selects one point and counts the tangent
handles in the accessibility tree.

Size: one change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a4f4dc5ae1affea24): Written 2026-12-22, not built or run: see docs/plans/untested/editor-curves-keep-their-shape.md
