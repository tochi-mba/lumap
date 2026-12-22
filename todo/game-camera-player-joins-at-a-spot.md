---
id: game-camera-player-joins-at-a-spot
title: "A second player with a torch or a hand joins at a marked spot on the wall"
status: open
priority: 3
area: game
files: [crates/lumap-session/src/state/game_input.rs, crates/lumap-core/src/arcade/table.rs]
depends: [game-join-screen-on-the-wall]
added: 2026-12-15
---
What is left of 'the camera really plays'. Done: hands are asked for, the camera opens only for the choice, an old place is forgotten, the light finder knows the game's light, a lamp that never moves plays nothing.

Wanted: while a game waits to start, a ring on the wall says 'stand here'. A hand or a light that stays in it for two seconds is a player of its own, with a colour, beside the pads. Today the camera moves Player 1's cursor. Also: look for hands 10 times a second in a game, and fall back to the light alone when one look takes over 60 ms (measure it on the weak laptop first).

Done when: a test with a pad and a light in the ring has two players, each with a cursor.

Added 2026-12-22 (to-do review).

Where it lives: `crates/lumap-session/src/state/game_input.rs` (it has `camera_play_warning`; the seat rule "pad
pressing alone owns seat 1 until another second player joins" is there), seats in
`crates/lumap-session/src/state/player_seats.rs` and `game_players.rs`, the lobby in
`crates/lumap-core/src/arcade/lobby.rs` and `lobby_seat.rs`, the table in `arcade/table.rs`.

On the wall: while a game waits to start, a ring about two hand-widths across glows softly
at chest height near one side, with the words "Stand here to play" under it. A hand or a
torch held inside it fills the ring round like a clock in two seconds; then it turns the
player's colour, says "Player 2", and a cursor in that colour follows the hand. Taking the
hand away before it is full empties it. The ring does not blink.

UI/UX:
- On the Game card (`crates/lumap-app/src/editor/panels/steps/game.rs`) the row that asks for hands gains one line:
  "A second player can join at the ring on the wall." Nothing to set.
- If the camera does not see the wall the ring is not drawn and the card says why with "Aim
  it" (`every-feature-asks-the-camera-first`).
- If one look for hands takes over 60 ms lumap follows the torch only and the card says:
  "This computer is too slow to follow hands in a game. A torch or a phone's light works."
- A joined camera player leaves by standing away for 5 s between rounds, or from the card
  ("Remove Player 2"), never in the middle of a round by a moment's loss.
- A lamp that never moves joins nothing (already so: keep the test).
- Colours are paired with a number by the cursor, so players are not told apart by colour
  alone.
- Guide: `docs/interactive/players.md`; `CHANGELOG.md` line; a `tryout/` card for the real
  wall and the weak laptop's timing.

Done looks like, added: the test with a pad and a light in the ring goes through the real
game input (fake camera frames into the session), finds two players each with a cursor, and
finds that a light held for one second joins nobody; a UI test reads the card's line.

Size: one change; the 60 ms measurement on the weak laptop is a try-out card first.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-game-camera-player-joins-at-a-spot.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs game-join-screen-on-the-wall; added to depends.
