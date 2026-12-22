---
id: camera-opened-by-overheard-talk-after-an-alert
title: A program's alert cannot leave the camera open to overheard talk
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/state/companion_view.rs, crates/lumap-session/src/state/companion_tell.rs]
depends: []
added: 2026-12-22
---
Found reading companion-view-waits-for-a-person: after a program sends the companion an alert mood, the follow-up window may let talk the microphone overhears count as the person who lets the camera's picture leave, for about 30 seconds. A program is not a person (D12) and neither is a voice nobody addressed to lumap. Done when a test drives an alert from a program, then overheard speech with the mic open, and no picture leaves; only a press or a typed word in the app lets it. Safety work: build and test it before it lands, with a second reader.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, w4/camera-opened-by-overheard-talk-after-an-alert): Written 2026-12-22, not built or run: see docs/plans/untested/camera-opened-by-overheard-talk-after-an-alert.md
