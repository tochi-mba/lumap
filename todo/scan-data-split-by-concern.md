---
id: scan-data-split-by-concern
title: What a scan knows, and how it is saved, are two files
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** 70 `.rs` files are at 950 lines or more (51 on 2026-12-20), 26 of them at 990 or more and two at exactly 1000, the limit `cargo xtask file-lengths` holds. None is over it. No other kind of file is near. `crates/lumap-session/src/scan/data.rs` (963 lines) is listed by 25 to-dos.

**What to do.** `ScanData` keeps its fields and its small readers. Saving and loading (`save`, `load` and `RawScan`) go to a file under `scan/data/`, and the pictures made from a scan (`relief`, `relief_picture`, `unreached_heat`, `downscale_rgba`) to another; making a changed copy (`with_readings`, `with_closeup`, `shifted`) may be a third. Moves only: public paths stay the same through `pub use`, so no caller changes.

**Done looks like.** `scan/data.rs` is under 700 lines, each new file has one concern that its first line names, and no new file is over 700. A scan folder written before the change loads the same after it.

**How it is proved.** `cargo xtask file-lengths`; `cargo nextest run -p lumap-session --all-features` gives the same number of tests and the same results before and after; `git diff --color-moved` shows moved lines, `use` lines and visibility only.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** But it holds the code that writes and reads a person's scans, so it is built and has a second reviewer before landing.

## Docs & ADRs to update

- `CLAUDE.md`, Layout, `lumap-session`: the new file if it names the old one.
- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
