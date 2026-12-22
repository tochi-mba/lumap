---
id: osc-blackout-first-and-says-no
title: OSC: blackout is never stuck behind a fader flood, refusals are said, cue state is sent back
status: open
priority: 1
area: control
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer), read from the code, not run. OSC runs 64 messages a frame in arrival order and drops the oldest past 4,096 (editor_ops.rs 13, 16), so a fader flood delays or loses /show/blackout. Refused or mistyped OSC is logged at debug only (owner_only.rs 47); no cue state is ever sent back. About 30 working addresses are missing from docs/reference/osc.md, among them /source/<id>/color/<r|g|b|a>, six /game/*, six /ambient/* and /screens/cover; none is documented but missing. MIDI is opened once at start and never reopened after an unplug (midi.rs 36, editor/mod.rs 544). Remote and MCP keys are made fresh at every start (web/mod.rs 717), so scripts and AI client set-ups break on each restart. Done: transport and blackout messages are taken first and never dropped; faders are coalesced per address; a refused message is counted in the status bar and answered on /lumap/error; /cue/active and /cue/next go out; osc.md is made from the code's address table and check-site-docs fails when one is missing; MIDI comes back when plugged in; keys are kept in this computer's settings with 'New key'.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
