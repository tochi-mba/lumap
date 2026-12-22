---
id: dropped-folder-takes-its-files-in-number-order
title: A dropped folder of photos is taken in number order: 2 before 10
status: open
priority: 2
area: sources
files: [crates/lumap-session/src/state/dropped.rs]
depends: [frame-folders-play-in-number-order]
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** `Handed::folder` in `dropped.rs` sorts what is in a dropped folder by letters (`inside.sort()`). Photos named 1 to 30 with a gap are handed over as 1, 10, 11, and because only the first 20 are taken, the wrong ones are left out. A folder that counts as a film (25 or more numbered in a row) is handed over whole and is not affected.

**Done looks like.** `inside` is sorted with `lumap_sources::sequence::numbered_order` (make it `pub`; do not write a second one). A test drops a folder with IMG_1, IMG_2, IMG_10 through the real drop and finds *One after another* in that order.

**UI/UX.** Nothing new to press or read.

## Docs & ADRs to update

- `docs/design/media.md`, *Several files at once*: one sentence on the order.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
