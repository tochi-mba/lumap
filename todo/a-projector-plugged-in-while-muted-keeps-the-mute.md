---
id: a-projector-plugged-in-while-muted-keeps-the-mute
title: A projector plugged in during a muted party keeps the mute and the song
status: open
priority: 3
area: live
files: [crates/lumap-app/src/editor/party.rs, crates/lumap-session/src/state/music.rs, crates/lumap-session/src/state/session.rs, crates/lumap-app/src/editor/ui_tests/party_tests.rs]
depends: []
added: 2026-12-22
---
Found by the last reading of `keys-that-act-in-a-live-show`, from the code, not run.

**What a person sees today.** A party runs live and is muted with `M`. Somebody plugs in the projector. lumap leaves the show, places the projector and goes live again by itself, because placing is an edit. Leaving lifts the mute and stops the song, so the room is no longer muted and the music is gone. The line that says that the music has stopped is written over at once by "The projector is here: the party has moved onto it."

**What they should see.** The party moves onto the projector and nothing about the sound changes: still muted, the song running on in silence, and `M` brings it back where the show is. With the sound on, the song plays through the move without a gap, as today.

**Where.** `crates/lumap-app/src/editor/party.rs`, about lines 554 to 560: `exit_show_mode` and then `party_goes_live`, which calls `enter_show_mode`. `exit_show_mode` calls `end_show_mute` (`music.rs`), and `enter_show_mode` (`session.rs`) puts `show_muted` off. A playlist's next show already carries the mute over by hand (`play_next_show` in `playlist.rs`). The song must not be stopped in between, so putting `show_muted` back afterwards is not enough: the move needs a way out of the show that is not its end. No tick may run between the two while the mute is off.

**The test that proves it**, in `party_tests.rs`: a live party with a song on a `FakeOut`, `M`, a second monitor appears, one frame. The show is live, `show_is_muted()` is true, the song was neither stopped nor started again, and `M` ramps it up. The same without `M`: not muted, and the song goes on.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
