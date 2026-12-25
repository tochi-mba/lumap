---
id: music-card-says-what-it-hears
title: The Music card says in words what lumap hears from other apps, and never blames an app wrongly
status: open
priority: 2
area: music
files: [crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-session/src/state/new_show/party.rs, crates/lumap-sources/src/now_playing/outside.rs]
depends: []
added: 2026-12-22
---
Left over from `hear-anything-the-computer-plays` (audited 2026-12-22: the live ear, its bands and its beat are built and reach the looks, the room, the Audio scope and the Now playing bars).

1. **A wrong notice, read from the code, not seen.** Where Windows lets lumap leave its own sound out of what it captures, one of lumap's own songs gives silent samples while the speaker meter moves, which `ProtectedDetector` (now_playing/outside.rs) reads as "This app does not let its sound be heard". `Editor::hear_music` (state/editor_ops.rs) knows it (`own_sounding`) and `outside_music_notice` does not ask. Give the detector that fact, or say nothing while lumap's own sound plays; `tick_party` reads `last_outside.protected_stream` too. Test: a `FakeSystemSound` that is silent, a meter at 0.4, an own player sounding, one second: no notice.
2. **State in words** beside "React to any music this computer plays" (`OUTSIDE_MUSIC`, panels/steps/soundtrack.rs), one of: "Hearing music", "Nothing is playing", "No sound device: check the speaker in Windows' sound settings", "This app does not let its sound be heard: try another player", "Windows did not allow listening", "Using this show's own music". `OutsideHearing` has no state today: `SoundState` stops in outside.rs, and `Refused` is shown as the app's fault, so the last but one needs it passed up. Words, not a coloured dot.
3. **Off Windows** the switch can be ticked and does nothing (`StubSystemSound` says no device). Grey it and say "Only on Windows for now", through a question asked of live_input, never a cfg in the app.

UI/UX: Perform, Music card; the line "lumap listens only while this is on. The sound is never saved or sent." stays visible. Nothing new on the projector; Blackout untouched.

Done: a UI test flips the switch with a `FakeSystemSound` (`listen_outside_sound`) and reads the line for playing, silent, no device, refused and own music.

## Docs & ADRs to update

- CHANGELOG.md and `docs/perform/music.md` if a person would notice; no ADR expected.
- Implementer note: add any page, screenshot or try-out card you discover while building.
