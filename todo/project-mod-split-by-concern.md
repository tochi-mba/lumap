---
id: project-mod-split-by-concern
title: The project file's types and what can be done with them are in separate files
status: open
priority: 3
area: session
files: [crates/lumap-core/src/project/mod.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** 70 `.rs` files are at 950 lines or more (51 on 2026-12-20), 26 of them at 990 or more and two at exactly 1000, the limit `cargo xtask file-lengths` holds. None is over it. No other kind of file is near. `crates/lumap-core/src/project/mod.rs` (982 lines) is where every new field of a show goes; 7 to-dos list it and 12 name it.

**What to do.** `Project` and its fields, `SCHEMA_VERSION`, the errors and the `mod` lines stay. Moves: `Surface` and what belongs to it (`BlendMode`, `MadeFrom`, `FaceAnchor`, `Pin`) to a file beside `output.rs`; reading and writing (`from_toml`, `to_toml`, `load`, `save`) to one; finding, renaming, duplicating and the blend suggestion to one; `with_companion` and its two neighbours, with `companion_shape_tests`, to one. Moves only: public paths stay the same through `pub use`, so no caller changes.

**Done looks like.** `project/mod.rs` is under 700 lines, each new file has one concern that its first line names, and no new file is over 700. The order of the fields in the types is unchanged, so a saved show is the same text as before.

**How it is proved.** `cargo xtask file-lengths`; `cargo nextest run -p lumap-core --all-features` gives the same number of tests and the same results before and after; `git diff --color-moved` shows moved lines, `use` lines and visibility only.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** But it is the project format, so it is built and has a second reviewer before landing. Prove one thing more: every file in `examples/` and `tests/golden/cases/` saves to the same bytes before and after.

## Docs & ADRs to update

- `CLAUDE.md`, Layout, `lumap-core`: the new file if it names the old one.
- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
