---
id: rule-try-put-back-one-undo-step
title: A tried automation is one undo step, and says so when it could not put things back
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/rule_tries.rs]
depends: []
added: 2026-12-20
---
Left from first-automation-in-three-clicks: try_for_real can leave several undo steps, and when the owner edits during the ten seconds tick_rule_tries and restore_any_rule_try skip the put-back without a word. Make the trial one undo step, say when the put-back was skipped, and give 'Test fire this zone' (control_menus.rs) the same for-real name as Try it. Done when a test edits during a trial and finds one undo step and the sentence.

## Docs & ADRs to update

- The page that describes it under docs/, docs/terms.json for new names, CHANGELOG.md.
