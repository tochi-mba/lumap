---
id: one-percent-decoder
title: One decoder for %20 and the like instead of five
status: open
priority: 3
area: app
files: [crates/lumap-sources/src/live_input/clipboard.rs, crates/lumap-sources/src/live_input/notice_pictures.rs, crates/lumap-sources/src/live_input/camera/netcam_discover.rs, crates/lumap-control/src/web/cast.rs, crates/lumap-control/src/lab/routes/mod.rs]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is true today.** `%20` and the like are turned into the bytes they stand for in five places: `unescape` in `clipboard.rs` (line 121), `percent_decode` in `notice_pictures.rs` (line 361), `percent_decode` in `netcam_discover.rs` (line 290), `pct_decode` in `cast.rs` (line 541) and `unescape` in `lab/routes/mod.rs` (line 280).

They do not agree. The ones in `notice_pictures.rs`, `cast.rs` and `lab/routes/mod.rs` read the two digits with `u8::from_str_radix`, which takes a plus sign: `%+1` becomes the byte 1 instead of staying as written. What is not text after decoding is `None` in one and replaced by a mark in the others.

**Why it matters.** The name of a photo sent from a phone and the path of a copied file go through these. A file with an odd name is found one way and not the other, and a mend has to be made five times.

**Done looks like.** One function in `lumap-core` that gives the bytes: a `%` that begins no pair of hex digits stays. Each caller keeps its own rule for bytes that are not text, and the lab keeps its rule that `+` is a space. The five copies are gone.

**How it is proved.** Unit tests of the one function: `%20`, `%C3%A9`, `%41%zz`, `%+1`, `a%2`, `%` alone, small and capital digits. The callers' own tests pass unchanged, and a cast whose file name holds `%+1` keeps it.

## Docs & ADRs to update

- `CHANGELOG.md` only if a person would notice.
- ADR: none expected.
