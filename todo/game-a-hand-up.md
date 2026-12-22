---
id: game-a-hand-up
title: Whoever is behind gets help they can use when they like, so a child and a gamer both want another round
status: open
priority: 3
area: game
files: [crates/lumap-app/src/editor/panels/steps/game.rs]
depends: [game-join-screen-on-the-wall]
added: 2026-12-15
---
The plan: A hand up.

**What:** whoever is behind gets a help button that comes back over time: a wider brush, a second
life, a light that waits. They choose when. The next round starts a little easier or harder for
each person.
**Why the user would notice:** a child and a gamer both want another round.
**How:** `arcade/handicap.rs`: an amount from 0 to 1 per player, moved by 0.15 after a round by
how far apart the places were. It changes only what a player can do (reach, brush, lives, the
beat's window), never their speed and never the score. The help is charged by being behind, used
with Triangle or Y or a button on the phone, and seen by all as a ring round the cursor. It makes
a comeback possible and does not promise one. Off in one click for people who want none. Alone,
the same number follows the last five rounds, in place of a difficulty that restarts the game.
**Files:** `arcade/{handicap,table,cool,paint,beat}.rs`, `chase/`, `panels/steps/game.rs`.
**Needs:** `game-everybody-in` (not on the list: done or renamed).
**Risk and fallback:** it feels like cheating if hidden, so it is always shown.
**Done when:** in 1000 bot games a player half as good wins between 25 and 40 in 100; with it off,
the old numbers.
**Size:** medium. **Value:** 4. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.

Note (2026-12-15, games): Tried in a small model of Light Chase (three panels, the second player at half the first one's speed, 500 rounds each): a longer reach alone has to be very long. With reach times 1 + 3 x help the slower one wins 24 in 100 at Chill, 17 at Normal and 7 at Arcade, with 2 x help 9, 7 and 2. So help the one behind in a second way as well (their catch holds the light a moment, or counts double). Moving help up 0.1 after a lost round and down 0.2 after a won one settles near one win in three when the help is strong enough.

Added 2026-12-22 (to-do review).

Checked: `crates/lumap-core/src/arcade/` has `table.rs`, `cool.rs`, `paint.rs`, `beat.rs`,
`chase/` and `tuning.rs`; `handicap.rs` is not there yet. The Game card is
`crates/lumap-app/src/editor/panels/steps/game.rs` (it has `difficulty_row` and the best scores). `game-everybody-in`,
named under Needs, is not on the list any more.

On the wall: the player who is behind has a thin ring round their cursor that fills as they
fall behind. When it is full it glows gently (no blinking) and the words "Help ready" sit by
their score for 2 s. Pressing Triangle or Y, or the phone's button, spends it: the ring
empties and for a few seconds their brush is wider, or they have one more life, or the light
waits for them. Everybody can see whose ring is filling: nothing is hidden.

UI/UX:
- On the Game card: a switch "Help for whoever is behind" (on by default), with the hover
  line "The player who is behind gets a help button now and then. It never changes the
  score." Off in one click, and remembered for this show.
- On the wall before a round, one line under the names the first time: "Behind? Press
  Triangle (or Y) when your ring is full."
- On the phone's game pad a button "Help" that is disabled with the words "Not ready" until
  the ring is full (not greyed alone).
- Alone: no switch needed; the next round is a little easier or harder, and the card says
  "Follows how your last five rounds went" in place of a difficulty that restarts the game.
- Mistakes: pressing with an empty ring does nothing and the pad gives one short buzz; a
  pad without the button uses the phone or the key shown on the card.
- The switch has an accessible name and a parameter address (so a cue or OSC can set it);
  the ring is told from the cursor by shape, not colour alone. Frame time is unchanged: one
  ring per player.
- Guide: `docs/interactive/room-games.md` and `each-game.md`; `docs/reference/shortcuts.md`
  is generated: add the key where the list is made; `CHANGELOG.md` line.

Done looks like, added: a UI test in `crates/lumap-app/src/editor/ui_tests/game_tests.rs` turns the switch off and
on and starts a round; a session test drives two players through the real game input, lets
one fall behind, presses the help and finds the wider reach and the same score rule.

Note for whoever takes it: the note of 2026-12-15 shows reach alone is not enough; build the
second kind of help with it.

Split when taken, if it grows: `arcade/handicap.rs` with the bot games (core); then the
ring, the button, the switch and the phone.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs game-join-screen-on-the-wall; added to depends.
