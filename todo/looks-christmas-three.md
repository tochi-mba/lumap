---
id: looks-christmas-three
title: Bring in the three Christmas looks: Winter window, Christmas tree and Fireside
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/library/mod.rs, crates/lumap-core/src/looks.rs]
depends: [owner-decisions-2026-12-22]
added: 2026-12-22
---
Split from looks-for-the-big-days (its part 1). Waits on the owner, decision D13 in owner-decisions-2026-12-22: the work exists only on the owner's PC, on the local branch refs/heads/todo/big-days at 75e31813, never pushed. Do not start it again from nothing.

What is there: "Winter window", "Christmas tree" and "Fireside", finished to look at (the lead looked at fireside-wide, christmas-tree-door and winter-window-wide-moments: all three good). Tests, clippy and the app's build never ran on it. Its new field `own` on `SourceKind::Generator` touches about 20 files.

The blocker is cost: median frame 48 ms (window), 44 ms (tree) and 114 ms (fireside) at 969x535 on a loaded PC, against a target of 8; the first frame took 0.4 to 2.7 s. Untried cuts: SIDE in big_days/mod.rs from 720 to 480 (about 2.2 times cheaper), 30 frames a second, or the graphics card (todo/looks-drawn-by-the-graphics-card.md, the real fix).

Safety: no place may rise by a tenth of full light more than three times in any second, at any speed up to 10 and -10 and with any music; nothing pure white; it comes and goes eased; safe by how it is drawn, with no arm in `project/flashing.rs`. It was drawn before that rule was measured place by place: count it.

UI/UX: Library, "Looks", category Seasonal, and found by "christmas" (`crates/lumap-core/src/looks/occasions.rs`). One press puts it on the chosen surface, one undo takes it off.

Done looks like: `generator_costs` in release shows the three near the other looks and `no_generator_costs_many_times_what_the_others_do` is green; the flash and wall tests pass; a UI test in `ui_tests/looks_tests.rs` for each clicks its tile and finds it on the surface; a search for christmas finds them; the sheet from `render_look_previews` was looked at.

## Docs & ADRs to update

- `docs/design/looks.md` or the page that lists the looks, then `cargo xtask docs`; the look's name in `docs/terms.json` and the counts of looks.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` (under 0.16.1). ADR: none expected.
