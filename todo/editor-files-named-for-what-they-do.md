---
id: editor-files-named-for-what-they-do
title: No file in the editor or the session is named after a batch
status: open
priority: 3
area: session
files: [crates/lumap-session/src/state/control_batch7.rs, crates/lumap-session/src/state/control_room_ext.rs, crates/lumap-session/src/state/mod.rs, crates/lumap-app/src/editor/batch7_sync.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/ui_tests/mod.rs, crates/lumap-app/src/editor/ui_tests/batch4_tests.rs, crates/lumap-app/src/editor/ui_tests/batch5_tests.rs, crates/lumap-app/src/editor/ui_tests/lab_batch3_tests.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** Six files are named after a delivery batch or after being the overflow of another file:
- `state/control_batch7.rs` (456 lines): the phone's touchpad and keyboard, covering the screens, and part of the state sent to phones.
- `state/control_room_ext.rs` (502 lines; its first line says "Batch 6"): bedside dock, soundboard, shortcuts and sketch commands, their state for phones, and the actions of a wall button or a rule.
- `editor/batch7_sync.rs` (328 lines): hiding windows from capture, cover on lock, the known phones, the top bar's Cover button and pointer warning, the outline of the screen picker.
- Tests: `ui_tests/batch4_tests.rs`, `batch5_tests.rs` and `lab_batch3_tests.rs`. The first review did not list these three.
Functions carry the names too: `tick_batch7`, `run_batch6_remote_command`, `run_batch7_remote_command`, `dispatch_batch6_control`, `populate_batch6_remote_state`, `populate_batch7_remote_state`; so do two egui ids in `batch7_sync.rs`.

**What to do.** Regroup by concern and rename the functions. The tests go to files named after what they prove (style packs and glare, the assistant panel, the lab's progress card). Moves only. `stage_v2.rs` and `tests_v2.rs` stay: version 2 is the version of `stage.json`. `pad_more.rs` stays: it is what opens under More. Two to-dos name these files in their text (`rumble-goes-through-the-command-bus`, `scan-work-off-the-frame`): correct them in the same change.

**Done looks like.** A search for `batch[0-9]` in file names and in `crates/lumap-session` and `crates/lumap-app` finds nothing, and no file name ends in `_ext`. Test functions keep their names and their bodies.

**How it is proved.** `cargo nextest run -p lumap-session -p lumap-app --all-features` has the same number of tests with the same results before and after (some fail on the branch today: list them), and `git diff --color-moved` shows moved lines and paths only.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** It moves the code that covers the screens for privacy, so build it, run those tests and have a second reader before landing.

## Docs & ADRs to update

- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- `CLAUDE.md`, Layout: the new names if it lists them.
- ADR: none expected.
