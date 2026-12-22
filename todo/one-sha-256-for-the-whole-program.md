---
id: one-sha-256-for-the-whole-program
title: One SHA-256 in the code instead of three
status: open
priority: 3
area: app
files: [crates/lumap-session/src/update/offer.rs, crates/lumap-control/src/web/phones/icons.rs, xtask/src/shelf/sha256.rs, crates/lumap-core/src/lib.rs]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is true today.** The same digest is written out three times: `crates/lumap-session/src/update/offer.rs` (from line 261: `Sha256`, `sha256_hex`, `sha256_file_hex`; the updater, and the key of the finishing tile), `crates/lumap-control/src/web/phones/icons.rs` (from line 8: `sha256`, `hmac_sha256`; the remembered phones) and `xtask/src/shelf/sha256.rs` (the files of the Shelf). The last says why it is there: `xtask` should not build the whole editor for it.

**Why it matters.** It decides whether an installer is run, whether a phone is let in and whether a downloaded thing is the right one. A fault mended in one copy stays in the others, and the phones' copy lies in a file about icons.

**Done looks like.** One module in `lumap-core`, which all three already build on, with the digest in pieces, of a slice, and the HMAC. No file reading in it: `sha256_file_hex` stays with the updater and feeds it. The three copies are gone. No digest changes, so remembered phones stay remembered.

**How it is proved.** The published test values (empty, `abc`, a long text, one fed in uneven pieces, and an HMAC of RFC 4231) in `lumap-core`. The updater's, the phones' and the Shelf's own tests pass unchanged. A phone record saved with the old code is still known.

It guards what is run and who comes in: a reviewer who did not write it reads the change.

## Docs & ADRs to update

- None for people: nothing they see changes.
- ADR: none expected.
