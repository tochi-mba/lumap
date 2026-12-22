---
id: library-needs-music-goes-when-music-plays
title: Library: 'needs music' goes from a tile while lumap hears music
status: open
priority: 3
area: library
files: []
depends: []
added: 2026-12-22
---
Found in the second reading of library-says-what-a-tile-needs-and-costs, 2026-12-22, read, not run. The words 'needs a camera', 'needs a gyro' and 'slow here' on a Library tile go when they stop being true. 'needs music' on Now playing and Audio scope does not: needs() in crates/lumap-app/src/editor/panels/steps/tile_needs.rs always adds it, also while a song plays. Ask the state those two widgets themselves run on (crates/lumap-sources/src/widget/source.rs: the media feed's track for Now playing, step_audio for Audio scope) and say the words only while there is nothing to move with; no second listener for it. Then take 'These words stay while music plays' out of docs/design/library.md. UI/UX: with no music the tile says 'needs music'; with music the words are gone and the hover says 'Moves with what is playing.' Done: a UI test with a fake reading sees the words go and come back.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
