---
id: look-birthday-with-a-name
title: New look: a birthday that shows a name
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/library/mod.rs, crates/lumap-core/src/looks.rs]
depends: [looks-short-text]
added: 2026-12-22
---
Split from looks-for-the-big-days (its part 4). A birthday look that shows a name. It needs a text on a look, which is `looks-short-text` (not built).

UI/UX: the look has a field "Name" under its own label in the inspector; empty shows "Happy birthday" alone; a name too long to read is refused with a sentence that says how many letters fit. Library, "Looks", category Seasonal, and found by "birthday" (`crates/lumap-core/src/looks/occasions.rs`). One press puts it on, one undo takes it off; during a show it is content like any look.

Safety: no place may rise by a tenth of full light more than three times in any second, at any speed up to 10 and -10 and with any music; nothing pure white; it comes and goes eased; safe by how it is drawn, with no arm in `project/flashing.rs`.

Done looks like: a UI test in `ui_tests/looks_tests.rs` clicks its tile, types a name and finds it on the source; a test on the drawn frames that the name changes the picture and that the longest one allowed is whole at 1:2, 1:1 and 4:1; the flash and wall tests pass; the cost is stated; the sheet was looked at.

## Docs & ADRs to update

- `docs/design/looks.md` or the page that lists the looks, then `cargo xtask docs`; the look's name in `docs/terms.json` and the counts of looks.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` (under 0.16.1). ADR: none expected.
