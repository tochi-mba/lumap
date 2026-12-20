---
id: rule-actions-bypass-undo
title: A rule's change to the show shows in Undo, or says why not
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/rules.rs]
depends: []
added: 2026-12-20
---
Rule actions apply patches straight to the project (Actor::Rule, handle_control, apply_patch) with no undo step, so after an automation fires by itself Undo skips it and the person's next edit records the rule's state as its own before. Decide whether a rule-made change is a named undo step (Automation: name) or deliberately not, build it, and say so on the page.

## Docs & ADRs to update

- docs/ambient/automations.md; CHANGELOG.md.
