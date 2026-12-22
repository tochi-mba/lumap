---
id: games-pause-restart-and-blackout
title: Games: a pause everyone can press, Restart is a hold and never the R key, and Blackout stops the clock
status: open
priority: 1
area: game
files: []
depends: []
added: 2026-12-22
---
Games audit 2026-12-22, read from the code, not run. Player 1's Options/Start and the R key restart at once and wipe all scores (game.rs 807, shortcuts.rs 142) while the Restart button asks first; no controller, phone or OSC way to pause exists. B darkens and mutes but the game keeps stepping, so lives and the clock run on in the dark (game.rs 472 is the only hold). A phone quiet for 3 s pauses the game for everybody and only the laptop's status line says why (player_seats.rs 641-643): no wall message, no 'Play without', and Resume looks to be undone on the next tick for up to 20 s (not run - confirm). Going live does not end a running game (session.rs 401), the game outranks the show, and live Esc no longer stops it (shortcuts.rs 406); the command bus refuses the other direction, so the two ways in disagree. Esc ends a whole game night without asking; a paused game shows nothing on the wall. UI/UX: Options/Start pauses and the wall says 'Paused - P2 pressed pause. Press again to go on' with Restart and End behind a hold (decided, D3: a game restart is a hold, never the R key, which is the recording key in the table of keys-that-act-in-a-live-show; R stops restarting a game); Blackout pauses; a lost phone gives the wall 'Waiting for Sam's phone - 10 ... or press X to play on without'; a game and a live show cannot both own the wall: starting one asks about the other. Done: UI tests for each, and /game/pause on OSC and the phone.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D3 decided: a game restart is a hold, not R (R records; keys-that-act-in-a-live-show owns the key table). Title and the UI sentence changed from 'Restart always asks'. Blackout leaves the show's music playing (music-mute-volume-and-songs-that-moved).
