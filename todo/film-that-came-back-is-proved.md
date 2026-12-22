---
id: film-that-came-back-is-proved
title: A test with the real decoder: a film whose file went away plays again when it is back
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/mend.rs, crates/lumap-sources/src/mend_tests.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** The original said such a film never comes back. By reading, that is no longer so: `mend.rs` looks for the file every few seconds and opens it again, and `docs/design/media.md` says so. But the tests in `mend_tests.rs` use photos and stand-ins; none there plays a real film that goes away and comes back.

**Done looks like.** A test (`LUMAP_REQUIRE_FFMPEG=1` on CI) opens a show whose film is missing, puts the film there and sees it play; and one that plays a film, has its decoder end with the file gone, and sees it go on from where it stopped when the file is back. If a test finds a fault, fix it here.

**UI/UX.** None: *Relink file...* and the words are there already.

## Docs & ADRs to update

- None if the tests pass as the code stands.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
