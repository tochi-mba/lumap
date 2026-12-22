---
id: two-ui-tests-fail-only-under-load
title: Two UI tests fail only when the machine is busy
status: open
priority: 2
area: tests
files: [crates/lumap-app/src/editor/ui_tests/beam_tests.rs, crates/lumap-app/src/editor/ui_tests/scan_again_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 in a full local run of the workspace on a four-core machine with a load of 15 (several builds at once). Each passes five times out of five when run alone, so each waits for a moment in time where it should wait for a state.

1. `beam_tests::a_camera_turned_since_its_scan_or_held_off_lets_no_light_through` fails at line 205, the assertion after `view.mirror = true; h.step()`. One step is taken and the answer of the camera's worker is expected in it.
2. `scan_again_tests::comparing_says_so_and_has_a_way_out` fails at line 382: after the click on Keep the scan, `reviewing()` is still true. The comment above already says a quick computer may be done comparing; a slow one is still comparing when the click lands.

What to do: find for each what the test is really waiting for (the worker's answer, the end of the comparing) and wait for THAT with the helper the neighbouring tests use (`until` or `settle` with a state check and a generous limit), never with a fixed number of steps. Do not loosen what is asserted. Then ask of the product: can a person be caught by the same race (a click on Keep the scan while it still compares does nothing and says nothing)? If so that is its own task with what the person sees.

Proof: each test run 200 times alone and 20 times with three copies of the whole lumap-app suite running beside it, no failure.

Nothing a person sees changes; this keeps CI from going red by chance.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Two more from the same full run, both in lumap-session, both pass three times out of three alone: state::quiet::tests::a_toast_a_lamp_and_a_buzz_are_held_too (quiet_tests.rs:94, 'a toast, not Hidden'; alone it takes 90 s, so it waits on the wall clock) and state::sketchpad::role_tests::a_guests_stream_carries_no_wall_item_labels_and_the_owners_does (sketch_role_tests.rs:42, unwrap of an Interrupted system call: a read that is not tried again after EINTR; check whether the product's own reader of that stream has the same hole).
