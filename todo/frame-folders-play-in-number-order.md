---
id: frame-folders-play-in-number-order
title: A folder of frames plays 1, 2, 10, 11, not 1, 10, 11, 2
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/sequence.rs, crates/lumap-sources/src/widget/files.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What was true.** `scan_folder` in `sequence.rs` sorted the files by their letters, so frames numbered without leading zeros played 1, 10, 11, 2. The photo frame widget listed its folder the same way (`widget/files.rs`).

**Done looks like.** Numbers in names compare as numbers in both places. Proved by unit tests of the order (leading zeros, no number, two numbers, capitals, ties) and by a sequence opened on a folder of pictures named 1, 2, 10, 11 whose frames come in that order.

**UI/UX.** Nothing new to press. A show that already uses such a folder plays it in the new order. Folders numbered with leading zeros play as before.

## Docs & ADRs to update

- `docs/design/media.md` (*Add a folder of numbered pictures as a film*) and the *Photo frame* row of `docs/design/widgets.md`: say that 2 comes before 10. Not written yet.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.

Note (2026-12-22, crew3): Written 2026-12-22, not built or run: see docs/plans/untested/frame-folders-play-in-number-order.md

Note (2026-12-22, crew3): The lyrics folder of the Kinetic lyrics widget is listed by the same function (files::listing, called by lyric_file in widget/media.rs), so when no file fits the song's title the one shown first can now be another one. The line in CHANGELOG.md names the numbered folder and the Photo frame only: add the lyrics folder there. docs/design/widgets.md line 67 still says 'in name order'.
