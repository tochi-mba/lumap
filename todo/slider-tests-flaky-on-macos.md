---
id: slider-tests-flaky-on-macos
title: The slider drag tests still fail now and then on macOS
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/ui_tests/slider_tests.rs]
depends: []
added: 2026-12-20
---
After PR 64 the drag tests in slider_tests.rs still fail on Tests (macos-latest): main at ef73efb7 failed in solid_pet_and_widget_edits_commit_single_undo_steps (slider_tests.rs:318), and PR 65 at 1d7299b8 failed in generator_speed_slider_retains_dragged_value_with_one_undo_step (:45, 'expected speed > 1.5 after drag, got 1'), a Plasma look that the PR does not change. The drag does not reach the slider: find out why on macOS (the rect read before the layout settled, or the drag's frames) and make the helper certain, instead of settling once more. Done when the macOS job passes ten runs in a row.

## Docs & ADRs to update

- None for people; CONTRIBUTING.md if the way to write a drag test changes.

Note (2026-12-20, claude/lumap-todos-1f7576): lumap-todos: slider_rect now takes the slider's place only when two looks in a row agree (it scrolled once and waited before). Not proven to be the cause: watch the macOS job.

Note (2026-12-22, worktree-agent-a41aab97414d01473): Written 2026-12-22, not built or run: see docs/plans/untested/slider-tests-flaky-on-macos.md. Cause argued from the source: the content's first picture arrives from the content thread after the test read the slider's place, moves the slider and changes its id. Stays open until macOS has passed ten runs in a row.
