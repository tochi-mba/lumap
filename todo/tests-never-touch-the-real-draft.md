---
id: tests-never-touch-the-real-draft
title: Running the tests never overwrites or deletes the owner's crash draft
status: open
priority: 1
area: tests
files: [crates/lumap-session/src/state/tests.rs]
depends: []
added: 2026-12-20
---
Test review 2026-12-20 (499 tests read against their code: 398 prove their name). state/tests.rs 233 save_load_autosave_round_trip writes the demo show to the real <config>/lumap/draft.lumap.toml.autosave and deletes it; no session test sets LUMAP_CONFIG_DIR. Make settings_path_in answer a temp folder in tests when there is no override (every crate's tests, not only the session's), and check the other tests that reach the real config, log or temp folder (voice.rs 700-708 deletes every wav in temp; update_tests.rs 77 reaches the real curl).

## Docs & ADRs to update

- CONTRIBUTING.md, Tests, if a rule changes.
