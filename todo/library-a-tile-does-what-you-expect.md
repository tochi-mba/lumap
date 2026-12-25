---
id: library-a-tile-does-what-you-expect
title: Library: a double-click leaves it on, a tile dropped on empty canvas makes a surface, Ctrl+K finds looks
status: open
priority: 1
area: library
files: []
depends: []
added: 2026-12-22
---
Library audit 2026-12-22, read from the code, not run. A second click on the same tile takes it off again (editor/panels/steps/content.rs 785), so a double-click - what a person who barely uses computers does - leaves the wall as it was. A tile dragged onto empty canvas or the Stage view does nothing, silently, while a dropped file in the same place makes a surface (steps/content_drop.rs 728, 678). Ctrl+K lists room effects and games but no look, widget, light or file (panels/command_palette.rs 261, 449). There are no favourites or recents; own files come sixth; looks already in the show are filtered out of 'In this show' (content_drop.rs 414), which sits after about sixty tiles. UI/UX: a click puts it on and shows 'On - click to take off' on the tile; a second click within half a second is ignored; a tile dropped on nothing makes a surface there, the same as a file; a heart on each tile and a first row 'Yours and recent'; Ctrl+K finds everything the Library holds. Done: UI tests for a double-click, a drop on empty canvas, and a look found by Ctrl+K; one undo for each.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the shelf of a person's own things has three names: 'Mine' (make-your-own-one-door), 'Yours and recent' (library-a-tile-does-what-you-expect) and today's 'In this show'. One shelf name, chosen by whichever lands first and added to one-word-for-one-thing.
