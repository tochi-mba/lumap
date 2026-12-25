---
id: picture-kinds-lumap-cannot-open-are-named
title: A HEIC, WebP or other picture lumap cannot open is named, with what to do
status: open
priority: 3
area: sources
files: [crates/lumap-session/src/state/dropped.rs, crates/lumap-sources/src/sequence.rs]
depends: []
added: 2026-12-22
---
Split out of media-opens-in-its-true-colours on 2026-12-22; read from the code, nothing was run.

**What is true today.** The original said these get only "unsupported". A dropped one already gets a sentence (`unusable` in `dropped.rs`: "is a kind of picture lumap cannot show. Save it as JPEG or PNG and drop that."), and the box of *Add media...* does not offer them. What is left: the sentence does not name the kind, and a file that is HEIC or WebP inside but named `.jpg` (some phones and web sites do that), or named in a show file, gives the decoder's own words.

**Done looks like.** One place that looks at a picture's first bytes and names HEIC, WebP, AVIF, TIFF or BMP, used by the drop and by the picture loader. Tests with a WebP named `.jpg` through the drop, and with one named in a show. Do not add support for the kinds here: that needs a new dependency and is a decision of its own.

**UI/UX.** "This is a HEIC photo. lumap cannot open those yet: save it as JPEG on your phone and add it again." On the computer only.

## Docs & ADRs to update

- `docs/design/media.md`, `docs/reference/troubleshooting.md`.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected.
