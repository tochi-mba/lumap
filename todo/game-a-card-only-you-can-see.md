---
id: game-a-card-only-you-can-see
title: A game can deal a card that only one player's phone shows
status: open
priority: 3
area: game
files: [crates/lumap-control/src/web/second_screen.rs, crates/lumap-control/assets/remote-pocket.js, docs/interactive/players.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The way is laid: `PrivateHand` in `web/second_screen.rs`, `player_hands` in the state the phone is sent, and `remote-pocket.js` draws it. Only tests ever fill `player_hands`; no game deals. `docs/interactive/players.md` says secret hands "are planned: no game deals one yet".

**What a person meets.** Nothing is missing on screen, but every game is played in the open: no hidden role, no secret word.

**Done looks like.** One game deals a hand through `player_hands` and uses it, or, if no game wants one, the field, the phone's part and the guide's sentence go. A test joins two players through the real routes, deals, and finds each hand in its own player's stream only: never in the other's, the host's, the crowd's, `/lab` or the log. A phone that leaves and comes back gets its own hand again.

**UI/UX.** The phone shows it face down with *Hold to look*, so a neighbour does not see it, and hides it when the page goes out of sight. A screen reader reads it only while it is held. The projector must never show a hand or whose it is: at most "Look at your phone". Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

**Split when taken.** 1. The stream keeps hands apart, with its test. 2. The game that deals.

## Docs & ADRs to update

- `docs/interactive/players.md`, `docs/interactive/each-game.md`, the card phones-as-players-and-crowd-voting.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
