---
id: live-guard-tests-pin-a-list
title: The live-show guard tests name every action and key that must change nothing
status: open
priority: 1
area: tests
files: [crates/lumap-app/src/editor/lab/act_tests.rs]
depends: []
added: 2026-12-20
---
Test review 2026-12-20 (499 tests read against their code: 398 prove their name). lab/act_tests.rs 250 asserts only inside if let Some(..) = refused_lab_action_live(..), the policy under test. ui_tests/show_tests.rs 116 says answers only go, blackout and escape, presses five keys, while shortcuts.rs 398-407 runs A, M and R live: decide whether those keys should work live, then pin a literal list. state/reconcile.rs 312 is assert!(error.is_some() || get.is_none()) and never calls redo: assert is_some, redo, assert again.

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.
