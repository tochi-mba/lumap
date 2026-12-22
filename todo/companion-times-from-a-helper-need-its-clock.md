---
id: companion-times-from-a-helper-need-its-clock
title: The companion's name counts only in words whose time lumap can trust
status: open
priority: 1
area: security
files: [crates/lumap-session/src/state/companion_mic.rs, crates/lumap-core/src/companion/privacy.rs, crates/lumap-session/src/state/companion_view_tests.rs, docs/developers/companion.md]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by reading the code and working the numbers, not run, in the last reading of camera-opened-by-overheard-talk-after-an-alert. drain_mic_events calls words timed when they carry start_s OR end_s, whatever those are worth. HubState::heard_span adds stream_offset_s, which is 0 until an open line with at_s came (and is kept from the last helper when a new one opens without it). So a LUMAP_STT_CMD helper that sends times but no at_s, times counted from the start of each utterance, only an end_s that includes more than 0.3 s of silence, or 0, negative or future times, puts lumap's own voice outside the deaf window, and the name in it still counts: a program that posts /api/companion/say with speak true and the companion's name opens the live camera view, which is the hole the timed rule closes for bare text. An open line read late (a frame that stood still) moves every later time by as much. The program cannot choose the helper or its times; lumap-ears does not exist yet, so only a helper somebody wrote is affected. Wanted: the name counts only when an open line with at_s came from this helper, start_s is there, and the span lies in the time that helper has been open and not after now; anything else is treated as untimed. The talk button stays as it is. Done: tests with the fake ears for each case above open no view, and a person's name with good times still does (the tests in companion_view_tests.rs send no open line now and need one). Security: built, tested and read by someone who did not write it before it lands.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
