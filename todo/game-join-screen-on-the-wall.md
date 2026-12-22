---
id: game-join-screen-on-the-wall
title: A join screen on the wall: press any button and your colour, shape and name appear
status: open
priority: 2
area: game
files: []
depends: []
added: 2026-12-15
---
Split from 'everybody in'. Today a controller joins a running game by its first press, with no screen before it.

Wanted: choosing a game first shows who is in, drawn with the games' own canvas (a new file beside crates/lumap-core/src/arcade/night.rs, which wraps a game the same way): each player's shape, colour and number, 'press any button to join', and the code for phones in the corner when the phone remote runs. It starts when everybody in holds Cross, or the host presses Play. One pad alone: a press and a two second count, so playing alone costs no click. Names are the pad's from the controllers list, or the colour's.

Done when: a test joins three of four pads, the game starts with three, and one pad alone starts by itself.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/games-join at 6972e73d in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example join_sheet; and LUMAP_PICTURES=<folder> with the lumap-app test pictures_of_the_game_card), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Drop commit 6972e73d (the sheet program) when merging. Also fixes: phones in seat 3 and later never played, an idle phone dropped out.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
