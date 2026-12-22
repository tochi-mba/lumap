---
id: game-launcher-screen
title: Interactive opens with the people, then the games as tiles with a moving picture
status: open
priority: 2
area: game
files: []
depends: []
added: 2026-12-15
---
Split from 'everybody in'. Today the Game card has seven equal tiles with no picture and no line that says who is here.

Wanted, in crates/lumap-app/src/editor/panels/steps/game.rs (it is long: put the new part in a file of its own): first a row of chips, one for each player, with colour, shape, name and battery, then the tiles. A tile has the game's own drawing run by a bot on this room's surfaces, twice a second and only while it is seen, the name, and how many can play ('1 to 8, in turns'). A tile that cannot be played says why on the tile ('Needs a camera and a scan'). Nobody here: 'Switch on a controller, scan the code with a phone, or use the arrows and Space'. One accent button, Play. While a game runs the same place has each player's chip with the score, then Pause, Next game and Stop; somebody away has a hollow chip that says so. Difficulty and sound, playing with a light, and the part for developers are folded. Two tiles in a row in a narrow window, then one. Every chip and tile has a spoken name.

Done when: UI tests find the chips and tiles by name at three widths, and a picture of the card was looked at.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-app/src/editor/panels/steps/game.rs is 601 lines; the tests that drive it are crates/lumap-app/src/editor/ui_tests/game_tests.rs (`every_built_in_game_has_a_tile_that_plays_it`, `the_play_banner_pauses_mutes_and_gives_the_wall_back`) and game_pictures.rs for looked-at pictures. Words already on the card that must keep working: `Stop game`, `Restart game`, `Game difficulty`, `Game sound volume`, `For game developers`.

**UI/UX, added to what is above:**
- Keyboard: Tab goes chips, tiles, Play; arrows move between tiles; Enter or Space plays the chosen tile. Esc stops a game, as today.
- A tile's moving picture is drawn at most twice a second and only while the card is seen, so an open Game card costs no frame time during a show. Measure: the editor's frame time with the card open against closed, in the pull request.
- No colour-only signal: a player away has a hollow chip and the word "away"; a tile that cannot be played is greyed and says why in words.
- Live show: the card is editor UI and never reaches the projector; Play is refused with the reason while another game or a show owns the wall, in the words the card uses today.
- Phone remote: the phone's Game tab is not changed here.
- Guide: docs/interactive/game-mode.md and docs/interactive/room-games.md, with a new picture of the card (rerun `render_doc_screenshots`). CHANGELOG.md: one line.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): 2026-12-22: same branch and state as game-join-screen-on-the-wall (refs/heads/todo/games-join, commit 4548b1b1). How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: Interactive's first card is claimed twice: 'opens with the people, then the games' (game-launcher-screen) and 'first card, above the games' for People and hands (things-that-answer-people). Whoever lands second fits the first.
