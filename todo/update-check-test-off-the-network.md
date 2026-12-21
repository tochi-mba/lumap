---
id: update-check-test-off-the-network
title: The update UI test checks for updates without the real network
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/ui_tests/update_tests.rs]
depends: []
added: 2026-12-21
---
the_update_mode_is_chosen_in_the_show_inspector_and_saved clicks Check for updates, which runs the real curl against GitHub from a test. Give the updater a way for a test to put a fake Fetcher in, and use it there. Also: the test sandbox folders (lumap-test-sandbox-<pid> in the temp folder) are never cleaned up.

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if the rule changes.
