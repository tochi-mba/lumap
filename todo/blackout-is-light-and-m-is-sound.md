---
id: blackout-is-light-and-m-is-sound
title: Blackout is light and M is sound: Blackout silences nothing
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/music.rs, crates/lumap-session/src/state/room_audio.rs, crates/lumap-session/src/state/game_dev.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-session/src/state/quiet.rs, crates/lumap-sources/src/ambient_sound.rs, crates/lumap-core/src/quiet.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, docs/perform/go-live.md, docs/perform/console.md, docs/ambient/sound.md, docs/adr/0015-one-place-decides-what-may-light-or-sound.md]
depends: []
added: 2026-12-22
---
Decided by the lead, 2026-12-22, on the ground of owner decision D3 (Blackout darkens the wall and the music plays on; M mutes all sound; Stop the show silences). The rule a person can remember is: B is light, M is sound. Today only the songs play on under Blackout. The ambient sound fades out, and the room's sounds, a game's sounds and the companion's voice are silent. They are to play on exactly as the songs do.

Where Blackout silences something now (read, not run):
- `dark_or_muted` in `state/music.rs`, asked by `effective_audio_env` (`room_audio.rs`) for the room's sounds and by the game's in `game_dev.rs`: it becomes the mute alone. The app's own game sounds have their mute set in the app; look for it there too.
- the `blackout` given to `ambient_sound.tick_mix` in `state/ambient.rs`, which makes the mix 0 in `crates/lumap-sources/src/ambient_sound.rs`. Look whether the visual mix it is given also falls under Blackout.
- the companion's tick in `companion_runtime.rs`, which stops the voice when `project.blackout`.
- `room_allows` in `crates/lumap-core/src/quiet.rs` gives 0 for every kind in a blackout: only the kinds that are light may. ADR 0015 says "Blackout stays black for everything, a safety alert too": still true of light, and it needs a sentence about sound.
- Not `night_status().asleep`: a sleeping room stays silent, and quiet hours too.
- A pad's buzz and light bar are not sound: leave them.

UI/UX:
- Blackout: the wall is dark at once and nothing that sounds changes, in the show and outside it. Ending it changes no sound either: no fade-in, no chime played late.
- The hover text of *Blackout* says "The sound plays on. M mutes it.", with *Stop all* as what silences the show. The guide says the rule in one line, "B is light, M is sound", and the pages that say Blackout silences the ambient sound are put right.
- `B` then `M` is dark and silent, in either order, and each key takes back only its own part.
- The phone's, OSC's and a rule's blackout do the same as the key.

Done: one test for each kind (song, ambient, room, game, companion) that it goes on under Blackout and is silent under M; one that Stop the show silences; the tests that say a blackout mutes (`room_audio.rs`, the jukebox's names) are changed with D3 named beside them.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
