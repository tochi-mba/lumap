---
id: a-safety-alert-is-never-cut-short
title: A safety alert's words are never cut short or replaced by another line
status: open
priority: 1
area: companion
files: [crates/lumap-sources/src/voice.rs, crates/lumap-sources/src/voice_tests.rs, crates/lumap-session/src/state/spoken.rs, crates/lumap-session/src/state/companion.rs, crates/lumap-session/src/state/companion_tell.rs, crates/lumap-session/src/state/quiet_tests.rs]
depends: []
added: 2026-12-22
---
Found by the last reading of the mend of `keys-that-act-in-a-live-show`, from the code, not run. Older than that change.

**What happens today.** A safety alert's rule has the companion say something, and a program can stop it from being heard:

- An empty `/companion/say` (OSC, `/api/companion/say`, MCP) goes to `CompanionCommand::Say` in `crates/lumap-session/src/state/companion.rs`, which calls `voice.stop()` for empty text. That drops what is said and what waits, an alert's too, with the sound on and under `M`.
- With the sound on, `VoicePlayer::give` (`crates/lumap-sources/src/voice.rs`) has one waiting place and the newest line takes it. An alert that waits behind a sentence is replaced by any line that comes after it, and is never said.
- A guest's "stop" (`hush_for_guest` in `companion_tell.rs`) and turning the companion off over the network (`SetEnabled(false)`) stop the voice as well.
- Any `Say` also puts its own words in the bubble on the wall in place of the alert's, also a line refused under `M`.

**What should happen.** An alert's line is finished unless a person at the computer stops it. No other line replaces it while it waits: other lines wait behind it or are dropped, and a second alert waits behind the first and does not replace it. An empty say from a program stops only lines that are no alert's (`keep_only_alerts` does that already). The alert's words stay in the bubble while they are said. Every line carries its mark (`SpokenLine::alert`): use that, make no second test. Go through every caller of `voice.stop()` and say for each whether it is a person at the computer. Focus, the quiet hours and Blackout are `a-safety-alert-is-heard-in-quiet-hours` and `blackout-is-light-and-m-is-sound`.

**The tests that prove it**, with `SpokenShow` in `quiet_tests.rs`, comparing what reached the `FakeOut`: an alert is being said and an empty `/companion/say` comes: it is not stopped and ends by itself, with the sound on and under `M`; an alert waits behind a chat line and two more chat lines come: the alert is said next; two alerts one after the other are both said; *Stop* pressed at the computer does cut it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
