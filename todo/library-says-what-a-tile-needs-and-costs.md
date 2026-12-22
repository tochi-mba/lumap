---
id: library-says-what-a-tile-needs-and-costs
title: Library: a real picture on every tile, Lighter on a slow one, and Spout senders from a list
status: open
priority: 2
area: library
files: []
depends: [slow-looks-are-said-and-eased]
added: 2026-12-22
---
Library audit 2026-12-22. Written 2026-12-22, not built or run (docs/plans/untested/library-says-what-a-tile-needs-and-costs.md): a tile says 'needs a camera', 'no camera', 'no hand tracking', 'needs a gyro', 'needs music' and 'slow here' on its picture, on hover and to a screen reader (lumap-app steps/tile_needs.rs, from the state the app runs on); the White, solid and Hidden Strip Lights tiles show their light (steps/tile_pictures.rs); 'Ideas for Christmas' stands above the looks in its weeks (occasions::near).

What is left:

1. 'Lighter' on the tile that says 'slow here': the one step-down of slow-looks-are-said-and-eased, not a second one. Until it exists the tile only says it.
2. A real picture for the tiles that are still drawn with lines: room effects, paint, the pet, the dome, the 3D illusions and the camera (steps/content_previews.rs draw_fallback_preview, steps/room_previews.rs): a still of the thing itself. Then a check that no tile is without one.
3. Spout senders picked from a list instead of typed (steps/content_drop.rs spout_fold). lumap_sources::live_input::spout_senders() lists what a running receiver last saw, so with no receiver yet it is empty: something has to look first.
4. 'Make unique' is for files only (steps/library_menu.rs source_items); a look or a widget wants it too.
5. The film kit sits under game developers (steps/game_kit.rs).
6. Remember for the session that a look was slow here, so that its tile says so after it is taken off, in words that are true then ('was slow here').

UI/UX: words on a tile are true at the moment they are shown. Done: a test with a slow fake look sees 'Lighter' on its tile and the look get quick; the check for pictures is in xtask.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C17: the tile's 'Lighter' is the one step-down of slow-looks-are-said-and-eased (added to depends); this to-do only adds the words on the tile. Audit U14: 'Christmas is four generic looks' is answered by christmas-in-the-room and looks-for-the-big-days.

Note (2026-12-22, worktree-agent-adbbdd7e768d07301): Written 2026-12-22, not built or run: see docs/plans/untested/library-says-what-a-tile-needs-and-costs.md
