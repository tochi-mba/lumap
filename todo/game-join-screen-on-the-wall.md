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

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-core/src/arcade/lobby.rs and lobby_seat.rs already hold the phones' side of joining (seats 1 to 8, the host, a Wi-Fi hint after 20 s with nobody, a 3 s heartbeat). Read them first: the wall's join screen should show those seats and the controllers' together, not keep a second list. crates/lumap-core/src/arcade/night.rs is the model for wrapping a game. "press any button" was not found by grep in crates/, so no join screen is in this tree; the note below says where the unmerged one is.

**On the wall:** black, with one big line "Press any button to join" in the middle of the largest surface, readable from the sofa. Each player who joins gets a coloured shape with a number and a name under it; shape and colour together, so nobody depends on colour alone. The phones' code sits small in a corner, only while the phone remote runs. When all hold Cross a ring fills for one second and the game begins. One pad alone: "Starting in 2" then "1".

**UI/UX:**
- It appears by itself after a game is chosen (the Game card's tile or the phone's Game tab); there is nothing new to find.
- Words: "Press any button to join", "Hold X when everybody is in" (say the button by the name the pad shows; Xbox pads have A), "Starting in 2". On the Game card the host has **Play** for the same.
- Mistakes: nobody joins for 20 s: the wall adds "Switch a controller on, or scan the code with a phone" (lobby.rs already times this for phones). A pad that goes away before the start loses its place and the others are not held up. More than eight: the ninth is told "Full: you play in the crowd" as lobby.rs has it.
- Stop: `Stop game` and Esc leave the join screen too. Blackout works over it. In a live show the join screen is the game's picture on the surfaces, never editor UI.
- The Game card shows the same list as chips with spoken names ("Player 2, blue triangle, phone").
- Guide: docs/interactive/players.md and docs/interactive/room-games.md. CHANGELOG.md: one line.

**Safety:** no flashing; the ring fills smoothly; text is not full white on black at full level (hold it at the level the other games' words use).

**Frame time:** shapes and a few words: measure with the other games' draw, 8 ms at 960x540.

**Done looks like:** the test in the to-do (three of four pads join, the game starts with three; one pad alone starts by itself) drives the editor's real input path for controllers, not a seat list built by hand; a UI test finds the chips on the Game card by name; a picture of the join screen was looked at.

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

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/games-join at 6972e73d in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example join_sheet; and LUMAP_PICTURES=<folder> with the lumap-app test pictures_of_the_game_card), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Drop commit 6972e73d (the sheet program) when merging. Also fixes: phones in seat 3 and later never played, an idle phone dropped out.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
