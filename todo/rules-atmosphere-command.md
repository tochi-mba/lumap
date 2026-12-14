---
id: rules-atmosphere-command
title: Rules: an ApplyAtmosphere bus command so a rule's Atmosphere obeys show-mode policy
status: open
priority: 3
area: rules
files: [crates/lumap-core/src/command/catalog.rs, crates/lumap-session/src/state/rules.rs]
depends: []
added: 2026-12-14
---
RuleAction::AmbientPreset calls apply_ambient_preset directly (it waits while a show holds the wall), because the command catalog has no Atmosphere command and the rules worker could not edit command/{mod,meta,catalog}.rs. Add Command::ApplyAtmosphere{preset} with its live policy and send the rule's Atmosphere through dispatch. Done: a rule's Atmosphere in show mode is refused or allowed by the same policy as the companion's, with a test.
