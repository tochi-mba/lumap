---
id: try-then-go-live-keeps-the-show
title: Try it then Go live within ten seconds does not roll the show back at the end
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/state/rule_tries.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. state/session.rs 169-170 and rule_tries.rs 176-178, 203-206 (line numbers from before the one-undo-step change: check it still holds): settle the try in enter_show_mode. Also a camera dropout in an empty room counts as someone came in (ambient_presence.rs 383-386, rules_watch.rs 239-268): hold the last state for a grace period. motion_threshold = nan panics at start.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
