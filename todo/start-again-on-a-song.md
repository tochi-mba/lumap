---
id: start-again-on-a-song
title: Start again takes a look back to its beginning while a song plays
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/song_lock.rs]
depends: []
added: 2026-12-22
---
A look with a beginning that keeps the song's beat (Tetris, First dance) ignores Start again while a song with known beats plays: GeneratorSource::frame puts the phase at 0, and then SongLock::phase puts it where the song is. A dial named in GeneratorKind::dial_sets_its_length has the same gap: its restart and its wait of DIAL_SETTLES do nothing on a song, so the look changes on the spot.

Wanted: remember the song's beat at the restart, rounded to a whole number of the look's cycles, and give SongLock the song's place counted from there, so the look begins again and stays on the beat. While the dial settles, hold the look at 0 and take that beat when it is still. Forget it when the song goes back before it, stops or changes.

Done when: tests in generator/mod.rs with a song at beat 1800 show the first picture after Start again (and after a dial that sets a length moves), the look on the beat ten beats later, and a scrub back that leaves no look at a time before its beginning.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
