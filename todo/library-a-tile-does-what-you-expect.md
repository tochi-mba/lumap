---
id: library-a-tile-does-what-you-expect
title: Library: a tile says a click takes it off, hearts, and a first row of your own and recent things
status: open
priority: 1
area: library
files: []
depends: []
added: 2026-12-22
---
Library audit 2026-12-22. Written, not proved (docs/plans/untested/library-a-tile-does-what-you-expect.md): a double-click leaves a tile on, a tile let go on empty canvas or in the Stage view goes on a surface or makes one, and Ctrl+K finds looks, widgets, lights, patterns, live inputs, the films that come with lumap and own files. Left: (1) the words on a tile that is on: it says 'on now' or 'on <surface> now', and only the hover text says that a press takes it off; it should say 'On - click to take off' (LibraryMenu::attach in editor/panels/steps/library_menu.rs). (2) A heart on each tile and a first row of a person's own and recent things: own files come after the looks, widgets, creatures and room effects, and looks already in the show are left out of 'In this show' (own_content in steps/content_drop.rs). Hearts have to be kept in the settings file, so that part is built and tested, never written first. The row's name is the open question in the note below. (3) Ctrl+K does not find the scanned room's edges ('Light on <edge>', steps/content_features.rs). (4) CanvasState::area (editor/canvas.rs, stage.rs) and FileDrop::canvas (editor/file_drop.rs, set in editor/frame.rs) hold the same rectangle, and only the second is cleared while a scan hides the picture: keep one, set and cleared in frame.rs, for files and tiles alike. (5) Typing 'light' or 'look' in Ctrl+K fills the first rows with that sort of tile, since a line is also found by its sort: commands should come first when both match. Done: UI tests for a heart that is still there after a restart, for a look in the show standing in the first row, and for an edge found by Ctrl+K.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: the shelf of a person's own things has three names: 'Mine' (make-your-own-one-door), 'Yours and recent' (library-a-tile-does-what-you-expect) and today's 'In this show'. One shelf name, chosen by whichever lands first and added to one-word-for-one-thing.

Note (2026-12-22, worktree-agent-a807ccac5442a0763): Written 2026-12-22, not built or run: see docs/plans/untested/library-a-tile-does-what-you-expect.md
