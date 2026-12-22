---
id: a-guest-cannot-make-the-companion-act
title: A guest's words never make the companion act
status: open
priority: 1
area: security
files: [crates/lumap-session/src/state/companion_rights.rs, crates/lumap-control/src/web/companion.rs, crates/lumap-control/src/web/roles.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of the phone page's four changes, by reading, not run; it is so at the pull request's tip today, with or without those changes. A phone on a GUEST link (the code on the wall that any visitor scans), or a program holding that link, can POST to /api/companion/tell and what it says RUNS: it can change scene pieces, brightness and notes (taking any note off the wall included), end quiet or focus, turn scene sound on, move the companion, and have any words said aloud in the room (written only in quiet hours). It cannot say yes to an ask, start the paid model or spend, use the camera, save, scan, go live or undo. The limits today: 2000 characters; one CHANGE per 20 s per remembered phone, and unpaired phones share one; questions have no limit; joining again by the same invitation gives a fresh 20 s. A refusal by the session runs nothing but reaches the phone as 'done'. A guest's words also enter the event feed an outside AI reads as 'The person says: ...', not marked as a guest's. Decision D12 binds this (a program is not a person) and so does plain sense: a visitor is not the owner. The lead's decision 2026-12-22: a guest may ASK and read a written answer; a guest's words never make the companion change anything, never end quiet or focus, and are never said aloud; they are marked as a guest's wherever they are passed on; questions are limited per phone and per link. Done looks like: run_asked_command (state/companion_rights.rs) returns Err(why) for a guest and for a bare token, for every command that changes anything or makes sound, and the route passes that reason to the phone in plain words (never 'done'); the list of what each kind of link may ask is ONE table next to the roles table, with a test that walks every command the companion can run and asserts guest = refused unless the table says 'answer only'; a limit on questions (say six a minute per phone, twenty a minute per link) that joining again does not reset; the feed says 'A guest says: ...'; one test through the real route per item of the first sentence above, each failing today. Until this is done the phone page's guest 'Ask the companion' box stays switched off (GUEST_ASK_BOX in web/wire.rs, in the unlanded phone-page change). The companion's session side is the people-and-companion crew's: tell them when taking this. The light-and-people and secrets kind: second reader, then built and tested. UI/UX: the guest's page says in one line what a guest can do here (ask, and read the answer) so a refusal is never a surprise.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
