---
id: rig-ctrl-k-asks-the-shown-projector-about-the-fine-grid
title: Ctrl+K greys the fine grid by another projector than the one it goes to
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/library_list.rs, crates/lumap-app/src/editor/panels/command_palette/library.rs]
depends: []
added: 2026-12-22
---
Found by the second reading of rig-a-fine-grid-shows-how-true-the-scan-is, 2026-12-22. library_list::everything asks target_projector(editor, None), the first projector with a scan, whether the fine grid can go up; press_tile sends it to the projector the canvas shows. So with two projectors Ctrl+K can offer it and then refuse it with the reason, or grey it out (first one resized since its scan) though the shown one is fine. The Library's own tile asks the right one. Done looks like: everything takes the canvas, or the projector, and asks map::current_projector as fine_grid_ui::tile does; a kittest finds Fine grid from the scan through Ctrl+K in a show with two projectors, one scanned, and puts it up. No test drives the fine grid through Ctrl+K today.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
