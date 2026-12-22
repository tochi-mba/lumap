---
id: a-muted-microphone-says-what-still-listens
title: Muted says so while the microphone's helper may still be listening
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/state/companion_mic.rs, crates/lumap-session/src/state/companion_mic/helper.rs, crates/lumap-app/src/editor/panels/steps/companion_studio.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by reading the code, not run, in the last reading of companion-mic-helper-never-holds-the-frame. Two ways the card says only 'Microphone is muted.' while something may still listen. (1) For up to 20 s (SILENT) after muting, a helper that was ended and has not gone is not mentioned: SystemMicStt::fault is None until lingers is set. Nothing it hears reaches lumap in that time. (2) A LUMAP_STT_CMD that is a wrapper (a shell or .cmd file that starts the real recogniser): only the wrapper is killed. EarProcess::gone and wait look at the wrapper alone, so the bridge counts the helper as gone, says nothing, and starts a second one on unmute, while the first recogniser may still hold the microphone. It was so before that change too. Wanted: while an ended helper is not known to be gone the card says 'Closing the microphone...' in place of muted (after about half a second, so a normal close does not flicker); and either the helper's whole process tree is ended (platform code only in lumap-sources live_input) or the guide says that the command must be the recogniser itself. Done: a test with a helper that will not go sees the line before the 20 s; a test or the guide covers the wrapper.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
