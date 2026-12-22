---
id: to-do-files-from-other-apps-read-right
title: A to-do file written by another app shows its finished items as done
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/widget/kinds.rs, crates/lumap-sources/src/widget/files.rs]
depends: []
added: 2026-12-22
---
Found in the second reading of words-on-the-wall-tell-the-truth (2026-12-22), read from the code, not run.
`todo_items` in kinds.rs takes `[x]` only at the very start of a line. So:
- `- [x] Buy milk` (and `* [x]`), how Markdown and most notes apps write a list, is drawn as an open item named "[x] Buy milk": a finished thing shown as still to do, and since open items come first it now takes a row from a real one. `- [ ] Buy milk` is drawn as "[ ] Buy milk".
- A file that starts with a byte order mark (some Windows programs write one) has it stuck to its first line, so a first line `[x] ...` is open too. `str::trim` does not take it off, and `read_capped` in files.rs keeps it.

Done looks like: a `-` or `*` before a box is dropped and the box is read; a byte order mark at the start of a widget text file is dropped for all of them (lists, calendars, lyrics); a test in kinds.rs for each form and one in files.rs. In the same change remove `.take(8)` from `todo_items`: words.rs gives it one line at a time only to get round that, and `todo_rows` can then pass the whole text.

## Docs & ADRs to update

docs/design/widgets.md (the marks a list may use); CHANGELOG under Fixed.
