---
id: osc-feedback-not-to-itself
title: OSC feedback aimed at lumap's own port is refused
status: open
priority: 3
area: control
files: [crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-20
---
Plausible: feedback sent to this machine on the OSC port loops (control.rs 126-146). Refuse that target and say so. Also review 2026-12-20: /api/hook/<id> skips the token and an empty hook secret matches anything (lumap-control web/mod.rs 337, smart_home.rs 177-180): refuse an empty secret.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
