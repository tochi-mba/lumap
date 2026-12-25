---
id: library-says-what-a-tile-needs-and-costs
title: Library: a tile shows its picture, what it needs, and says when it is too slow for this computer
status: open
priority: 2
area: library
files: []
depends: [slow-looks-are-said-and-eased]
added: 2026-12-22
---
Library audit 2026-12-22, read from the code, not run. Slow looks get no warning: the only signs are an fps tooltip and a go-live line 'close heavy apps' with no fix (panels/golive.rs 87), though some Christmas looks take 44-114 ms against 8. Room effects, pet, 3D and camera tiles have line glyphs and four lights are a black box (steps/content_previews.rs 150); no tile says it needs a camera (steps/room.rs 289). Occasions are hidden search words: the chips appear only after a search fails (steps/content_looks.rs 131) and Christmas is four generic looks. 'Make unique' is for files only (steps/library_menu.rs 512), the film kit sits under game developers (steps/game_kit.rs 58), the Spout sender is typed by hand. UI/UX: every tile has a real picture (a still from lumap render) and small marks 'needs a camera', 'needs music', 'heavy'; a look that runs under the output's rate says so on the tile after a second and offers 'Lighter' (half size, 30 a second); the season's occasion is a row at the top in its weeks; Spout senders are picked from a list. Done: an xtask check that no tile is without a picture; a test with a slow fake look sees the warning and the lighter mode.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C17: the tile's 'Lighter' is the one step-down of slow-looks-are-said-and-eased (added to depends); this to-do only adds the words on the tile. Audit U14: 'Christmas is four generic looks' is answered by christmas-in-the-room and looks-for-the-big-days.
