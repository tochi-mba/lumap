---
id: a-rule-may-record-when-a-persons-own-key-set-it-off
title: An automation may start a recording when a person's own key set it off
status: later
priority: 3
area: security
files: [crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/control.rs, crates/lumap-core/src/recording.rs]
depends: []
added: 2026-12-22
---
Today an automation never starts a recording, whatever set it off (`recording_refused` in `state/control.rs`). A gentler rule: it may, when a person's own key or button on this computer set it off (a GO pressed by hand, a controller button), and never when a notification, OSC, a webhook, MCP, the clock, a camera zone or a hand sign did. `RuleEvent` does not say who caused it, so that has to travel with the event first (a cue GO can come from OSC).

Done: the cause travels with the event, one test for each kind of trigger, and the card's sentence says when it will start one.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
