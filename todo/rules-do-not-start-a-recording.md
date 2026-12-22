---
id: rules-do-not-start-a-recording
title: A rule set off by a hand sign, a clock or a sensor cannot start a recording
status: open
priority: 3
area: record
files: [crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/control.rs, crates/lumap-app/src/editor/panels/steps/rules_actions.rs]
depends: []
added: 2026-12-22
---
Found while reviewing paint-recentre-the-controller (2026-12-22), by reading; not tried. The rules panel does not offer it (`rules_pickers.rs` lists no record address), but a rule in a show file, however it got there, may hold a Param action with any address. rule_param sends it as SetParam from Actor::Rule, handle_control passes /record/start, /record/toggle and /record/active to record_control, and that asks the app to record. So such a rule starts a recording from any trigger. The owner's decision D2 says a recording starts only from a person: a key or button on the computer, or the owner's phone link; never a hand sign, a guest link, OSC from the network or an AI. Decide whether a controller button counts as a person. Done looks like: starting is refused for a rule with the reason in the rule's note, stopping still works, and a test fires a rule with a hand sign and sees no recording asked for; a wall button with the same action (execute_wall_rule_action) is held to the same rule. UI/UX: the rule's card says why in words.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
