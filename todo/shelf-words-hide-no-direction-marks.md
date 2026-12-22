---
id: shelf-words-hide-no-direction-marks
title: The Shelf: a name or description cannot hold hidden marks that make it read as something else
status: open
priority: 2
area: security
files: [xtask/src/shelf/thing.rs, xtask/src/shelf/tests.rs, docs/developers/shelf.md]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** `wrong_line` in `xtask/src/shelf/thing.rs` (line 237) refuses control characters with `char::is_control`. That covers line breaks and the like, not the invisible format characters: the text-direction marks (U+202A to U+202E, U+2066 to U+2069, U+200E, U+200F, U+061C) and the ones of no width (U+200B, U+2060, U+FEFF). `escape` in `xtask/src/site_docs/markdown.rs` (line 104) lets them through too. So a name, a line, a maker's name or a search word with a right-to-left override in it is listed, and its letters show in another order than they are written, on the card, on the thing's page and in `index.json`.

**What a person meets.** A thing whose name or maker reads as somebody else's, or text after it that runs backwards. Today only lumap's own people add things; this has to be shut before `shelf-people-send-their-own`.

**Done looks like.** Every text of `thing.toml` that is shown is refused when it holds one of these marks, the taken-down form (`name`, `why`) included, with a sentence that names the key and the mark by its number (`name holds a hidden character, U+202E; take it out`). Names in Arabic or Hebrew letters, accents and emoji still pass. The joiner inside an emoji (U+200D) and the one Persian and Indian scripts need (U+200C) are not refused.

**How it is proved.** A test in `xtask/src/shelf/tests.rs` that puts each mark in each text key of a thing, runs the check as `check-shelf` does and finds the key and the number; one with an Arabic name, a Hindi name and a joined emoji that pass.

## Docs & ADRs to update

- `docs/developers/shelf.md`: say it where the length of the texts is said.
- ADR: none expected.
