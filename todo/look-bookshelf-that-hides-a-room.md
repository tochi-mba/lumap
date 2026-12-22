---
id: look-bookshelf-that-hides-a-room
title: New look: a bookshelf that swings open on a hidden room
status: open
priority: 3
area: looks
files: [crates/lumap-sources/src/generator/library/mod.rs, crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-22
---
Split from looks-for-the-big-days (its part 5): a bookshelf that hides a room. It is for any day of the year. The other half of that part, a door that opens onto somewhere else, is look-the-lift and look-unzipped, both written: nothing is left of it here.

What is wanted: a drawn bookshelf that fills the surface, and now and then a slow swing or slide of it that shows a room behind, then closes. Books are counted from the surface's shape, so they are books on a door and on a wide wall, never slabs or slivers.

Safety: no place may rise by a tenth of full light more than three times in any second, at any speed up to 10 and -10 and with any music; nothing pure white; it comes and goes eased; safe by how it is drawn, with no arm in `project/flashing.rs`. The room behind is brighter than the shelf, so its edge is what to watch: it crosses a place once going and once coming back.

UI/UX: Library, "Looks", category Facade. One press, one undo. No new control.

Done looks like: tests on the drawn frames that a book is about the same shape at 1:2, 1:1 and 4:1 and that the shelf opens and closes without a cut; the count of rises at speed 10; a UI test puts it on a surface; its cost is stated.

## Docs & ADRs to update

- `docs/design/looks.md` or the page that lists the looks, then `cargo xtask docs`; the look's name in `docs/terms.json` and the counts of looks.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` (under 0.16.1). ADR: none expected.
