---
id: game-ended-with-share-opens-no-microphone
title: Games: ending a game by holding Share does not start push to talk
status: open
priority: 1
area: game
files: [crates/lumap-session/src/state/companion_mic.rs, crates/lumap-session/src/state/game_pause.rs]
depends: [games-pause-restart-and-blackout]
added: 2026-12-22
---
Second reading of games-pause-restart-and-blackout, 2026-12-22, read from the code, not run. Share (Back) held for 1.5 s on a paused game ends it (game_pause.rs). Share is also the companion's push to talk whenever no game runs (pad_push_to_talk in companion_mic.rs), so in the next frame, with the button still down, the companion begins to listen until it is let go. Wanted: a Share that was down when a game ended does not count as push to talk until it has been let go once, on the controller here and on the phone's pad alike. Done: a session test that ends a game with Share held, sees push to talk stay off while it is held, and on after it is let go and pressed again.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
