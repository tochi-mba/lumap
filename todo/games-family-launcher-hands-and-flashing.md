---
id: games-family-launcher-hands-and-flashing
title: Games: the launcher is for families, a hand can press start, and a win does not flood the wall white
status: open
priority: 2
area: game
files: []
depends: [made-things-stay-safe]
added: 2026-12-22
---
Games audit 2026-12-22, read from the code, not run. 'Connect your own game' sits among the family tiles and leads into Spout with the way back in a closed fold (game.rs 219, 341, 491); with no controller the only advice is 'Connect via DS4Windows (XInput or UDP port 26760...)' (gamepad_ui.rs 109). A camera player can only point: they cannot start, restart or press, the wall shows them 'SPACE TO START' (types.rs 173-187), and the 'Whack' starter can never score with a hand. Flashing has no limit and no setting: the round winner's colour floods every pixel (night.rs 574-577) and own games flash a surface on every point (own.rs 504); the docs have nothing on flashing, clearing the floor or volume (see made-things-stay-safe). Make your own game: the 'It costs' gap is live when nothing hurts (own_game.rs 122); 'Stay off ... first with 10 points' is a game everybody ties by standing still and is not flagged (own.rs 519-522, 276); 'Go by number' still says 'A new one lights' though nothing does (own.rs 454). Words: 'Exit to wall' is named in four places but the button is 'End the game' (arcade_banner.rs 23 against 129); the wall says 'Pad 2' where the scoreboard says 'P2'. Developer kit: an engine game gets only Cross and the left stick per player (game_osc.rs 96-97); phone seats 2-8 go out on /lumap/gamepad/p<seat>/..., which no doc lists and no kit script reads (player_seats.rs 469); the kit folder and Auto-sync are forgotten on restart (game.rs 216). UI/UX: the launcher shows games only, with 'For developers' as a quiet link at the foot; no controller offers 'Use your phone' with the code and 'Use your hands'; the wall's start words fit who is playing ('Hold your hand on START'); a win is a glow that eases, never a flood. Split when taken.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D7 decided: games are held by the one output limiter of made-things-stay-safe (three flashes a second, nothing a game can lift); added to depends, do not build a second limiter here.
