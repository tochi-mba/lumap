---
id: shelf-weight-limits-are-one-number
title: The Shelf: the heaviest film and picture are the same number in the film maker, both checks and the guide
status: open
priority: 3
area: site
files: [xtask/src/shelf/thing.rs, xtask/src/shelf_film.rs, crates/lumap-session/examples/shelf_film/film.rs, docs/developers/shelf.md]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** The same two files are weighed against different limits:

| Where | `poster.jpg` | `clip.mp4` |
| --- | --- | --- |
| `xtask/src/shelf/thing.rs` lines 70-71 (`check-shelf`) | 80 x 1024 = 81,920 bytes | 1536 x 1024 = 1,572,864 bytes |
| `xtask/src/shelf_film.rs` line 12 (`check-shelf-films`) | 80,000 bytes | 1,500,000 bytes |
| `crates/lumap-session/examples/shelf_film/film.rs` lines 40-41 (the film maker) | 80,000 bytes | 1,500,000 bytes |

**Why it matters.** A maker's own picture of 81,000 bytes passes `check-shelf` and is refused by `check-shelf-films`, and both say the limit is 80 KB.

**Done looks like.** One pair of limits, the smaller one (80,000 and 1,500,000 bytes, what the guide's 80 KB and 1.5 MB say). Both checks in `xtask` use the same constants. The film maker is in another crate: it uses them too, or a test fails when its two differ.

**How it is proved.** A test gives both checks a poster and a clip of exactly the limit and of one byte more, and both answer the same.

## Docs & ADRs to update

- `docs/developers/shelf.md`, the table of files, if a number changes.
- ADR: none expected.
