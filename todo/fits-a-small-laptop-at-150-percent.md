---
id: fits-a-small-laptop-at-150-percent
title: Window: it fits a 1366 x 768 laptop at 150 % and 200 % scaling
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/window_size.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. The minimum window is 800 x 500 pt (editor/window_size.rs 13). A 1366 x 768 laptop fits at 125 %, but at 150 % only 432 pt of height is left and at 200 % neither side fits; three sheets have fixed widths and two windows do not scroll. Done: minimum 640 x 400, every sheet is at most the window and scrolls, a UI test draws each workspace and sheet at 683 x 384 pt and finds every button inside the window.

Added 2026-12-22 (to-do review).

Where it lives (seen): `crates/lumap-app/src/editor/window_size.rs`, `pub const SMALLEST: [f32; 2] = [800.0, 500.0]`
(and `FIRST`, 1280 x 760). Layout tests that already draw at a small size are in
`crates/lumap-app/src/editor/ui_tests/layout_tests.rs` (1024 x 680) and `text_size_tests.rs`. The sheets are in
`crates/lumap-app/src/editor/panels/` (`dialogs.rs`, `file_sheet.rs`, `settings.rs`, `golive.rs`, `versions.rs`,
`confirm_delete.rs`): find the three fixed widths and the two windows that do not scroll by
drawing each at the small size.

UI/UX: a person with a small laptop and Windows set to 150 % (the default on many) can
reach every button. Nothing is cut off at the right or the bottom; a panel that does not fit
scrolls, and its main button (Save, Go live, Cancel) stays in view at the bottom rather
than scrolling away. The top bar's workspace names never wrap under each other: below a
width they keep their words and lose their padding first. Text size in Settings still works
at that window size. No change on the projector.

Done looks like, added: the UI test of the task (each workspace and each sheet at 683 x 384
pt, every widget with an accessible name inside the window's rectangle or inside a scroll
area), plus the go-live check and first light at that size. Rerun `render_doc_screenshots`
only if the default look changed.

Size: one change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the smallest window is 640x400 and is tested at 683x384 in fits-a-small-laptop-at-150-percent; quiet-screen-until-you-ask tests 1280 and 1536 only and should test the small size too.

Note (2026-12-22, worktree-agent-a656ad9b62f03f19a): Written 2026-12-22, not built or run: see docs/plans/untested/fits-a-small-laptop-at-150-percent.md. Left: Blackout in the top bar with the largest text at 200 % (525 x 295 pt), the live console at 683 x 384, and the scan's sheet, Co-Pilot drawer, lab menu, Earlier versions and unused scans at that size.
