---
id: looks-list-in-its-own-file
title: The list of looks is a file of its own, with room for the next look
status: open
priority: 3
area: looks
files: [crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** 70 `.rs` files are at 950 lines or more (51 on 2026-12-20), 26 of them at 990 or more and two at exactly 1000, the limit `cargo xtask file-lengths` holds. None is over it. No other kind of file is near. `crates/lumap-core/src/looks.rs` (969 lines) is the one most work runs into: 32 to-dos list it in `files:`.

**What to do.** The list `LOOKS` (about lines 201 to 662) moves whole to a file under `looks/`, in the order it has today; the tests (from about line 698 on) move to `looks/tests.rs`. `looks/occasions.rs` shows the pattern. Moves only: public paths stay the same through `pub use`, so no caller changes.

**Done looks like.** `looks.rs` is under 700 lines, each new file has one concern that its first line names, and no new file is over 700. The order of `LOOKS`, `BEST` and `FEATURED` is unchanged. Adding a look touches a file with at least 300 lines free.

**How it is proved.** `cargo xtask file-lengths`; `cargo nextest run -p lumap-core --all-features` gives the same number of tests and the same results before and after; `git diff --color-moved` shows moved lines, `use` lines and visibility only.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** Build it before landing. Take it early: many to-dos wait to add to this file, and each one written first makes this harder.

## Docs & ADRs to update

- `CLAUDE.md`, Layout, `lumap-core`: the new file if it names the old one.
- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
