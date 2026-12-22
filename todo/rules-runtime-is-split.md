---
id: rules-runtime-is-split
title: The rules runtime is split before it meets the 1000-line limit
status: open
priority: 2
area: session
files: [crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/rules_tests.rs]
depends: []
added: 2026-12-22
---
Found by the second reader of rumble-goes-through-the-command-bus on 2026-12-22: crates/lumap-session/src/state/rules.rs is 995 lines and its tests, rules_tests.rs, 991. cargo xtask file-lengths refuses a file over 1000, so a few more lines from anyone stop the build check.

Done looks like: what a fired rule does (execute_rule_actions to execute_webhook_action, with is_seen_on_the_wall and toast_text) is in its own module beside rule_steps.rs, named after what it does; receiving events and editing the rules stay in rules.rs. The tests that go with it move too. Only moved code and the visibility it needs: no behaviour changes and no test is edited. Both files end well under 900 lines, and cargo xtask ci passes. Take it when nobody else is in rules.rs.

## Docs & ADRs to update

- CLAUDE.md only if its layout list names the files; nothing a person sees changes.
