---
id: shelf-check-follows-no-links
title: The Shelf: making and checking it follows no links, and a thing has a largest size
status: open
priority: 2
area: security
files: [xtask/src/shelf/mod.rs, xtask/src/shelf/thing.rs, xtask/src/shelf/tests.rs, docs/developers/shelf.md]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** There is no install from the Shelf yet; this is about `cargo xtask shelf` and `check-shelf`.
- `read` in `xtask/src/shelf/thing.rs` (line 414) opens the poster, the film and the file with `std::fs::read`, which follows a symbolic link, and `all` (lines 507-517) does so for a thing's whole folder. A link in a change somebody sends is read from wherever it points on the computer that checks it. A picture or film read that way is copied into `site/shelf/`.
- `files` in `xtask/src/shelf/mod.rs` (lines 147-155) walks into linked folders under `site/shelf/`, and `cargo xtask shelf` deletes every file it found and did not make (line 195). With a link to a folder there, it deletes files outside the repository.
- The poster and the film have a limit, checked after the whole of them is in memory. The file a person gets has none, and nothing adds up a thing or the whole Shelf.

**Why it matters.** Whoever checks a thing somebody sent, or remakes the pages, can lose files of their own or have one published. A visitor can be given a file of any size.

**Done looks like.** A link anywhere in a thing's folder is refused by name, and one under `site/shelf/` stops the command before anything is written or deleted. The size is asked before a file is read. A thing's file has a largest size, written in the guide, and the check says when a thing or the whole of `shelf/` is over its limit (GitHub Pages holds a site to 1 GB).

**How it is proved.** Tests in `xtask/src/shelf/tests.rs`: a linked poster, a linked thing folder and a linked folder under `site/shelf/` with a file behind it that is still there after `run(root, true)`; a file one byte over the limit. Links are made on Unix only, through a small helper, so the check of platform code stays green.

`shelf-what-keeps-it-safe-and-honest` and `app-share-and-install` own what is inside a file somebody sent. This is only the folders in the repository.

## Docs & ADRs to update

- `docs/developers/shelf.md`: the largest size of a thing's file, and that links are refused.
- ADR: none expected.
