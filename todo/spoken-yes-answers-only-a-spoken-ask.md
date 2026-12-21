---
id: spoken-yes-answers-only-a-spoken-ask
title: Decide whether a spoken yes answers only an ask raised by voice or in lumap
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/state/companion_rights.rs]
depends: []
added: 2026-12-21
---
Owner's decision. Today a spoken yes can answer any waiting companion question, including one raised by a guest phone or an outside AI. Decide whether it should only answer a question the owner raised by voice or in lumap, then make may_say_yes say so. Split from companion-approve-route-attributed, whose route half is done.

## Docs & ADRs to update

- docs/adr/0007-companion-rights-and-undo-tonight.md, docs/developers/companion.md.
