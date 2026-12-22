---
id: a-card-pull-replaces-no-film
title: A clip pulled off a camera's card never replaces a file that is there
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/card_film.rs, crates/lumap-sources/src/recorder/montage.rs]
depends: []
added: 2026-12-22
---
Found by the second reading of recorder-leftovers-are-its-own, 2026-12-22, read from the code.

`card_film::pull` writes the clip into `<take> - <camera> card.card.tmp` with `File::create`, which empties whatever has that name and follows a link out of the folder. It then renames it onto `<take> - <camera> card.mp4` (or `.avi`), which replaces whatever is there: a clip pulled earlier (the camera has filmed another since, so that is a different film) or a file of the person's. When the copy fails it removes the `.card.tmp`, also one it did not make.

Wanted: make the part file with `files::make_new`, remove it only if this pull made it, and claim the finished name the same way before renaming, with a numbered name (`card 2`) when it is taken. The names must still be ones `takes::parse` lists as a film of the take, and the clip's sync file must go beside the name it really got. Look at the beat cut too: `montage::run` writes over `<cut>.making.mp4`, empties and removes a folder called `<cut>.parts`, and replaces the earlier cut.

UI/UX: no new controls. The line that says what was pulled names the file it really got.

Done looks like: a test pulls twice for one take with a file of the person's under each name, and every byte that was there before is there after. This can delete films if it is wrong: it is read by someone who did not write it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
