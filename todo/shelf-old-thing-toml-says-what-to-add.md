---
id: shelf-old-thing-toml-says-what-to-add
title: The Shelf: a thing.toml of an older form is told everything to change at once, in plain words
status: open
priority: 3
area: site
files: [xtask/src/shelf/thing.rs, xtask/src/shelf/tests.rs]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** `read` in `xtask/src/shelf/thing.rs` (lines 402-404) hands `thing.toml` to `toml::from_str::<Thing>` and prints the error as it comes. The form is strict (`deny_unknown_fields`, line 81) and has keys that must be there. The reader stops at the first fault, so a file written before `about` and `uses` were added is told `missing field` with one name; when that is mended, the next run names the next one. The words are the library's (`unknown field ..., expected one of ...` and a list of all the keys). `read_removed` (line 467) does the same.

**Why it matters.** The person who makes a thing runs the check again and again to learn one word each time, and never hears that the form itself has changed.

**Done looks like.** One run names every key that is missing, every key the form does not have and every value of the wrong kind, a plain line each (`about is missing: say in two or three sentences what it is`), and points to `docs/developers/shelf.md`. A thing that is right passes as before, and an unknown key is still refused.

**How it is proved.** Tests in `xtask/src/shelf/tests.rs`: a file without `about` and `uses` and with one key too many is told all three in one run; `a_key_nobody_reads_is_a_mistake` checks the new words.

## Docs & ADRs to update

- `docs/developers/shelf.md`: only if it quotes one of the sentences.
- ADR: none expected.
