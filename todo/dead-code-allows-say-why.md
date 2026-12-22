---
id: dead-code-allows-say-why
title: Every allow for dead code gives its reason, or the dead code goes
status: open
priority: 3
area: xtask
files: [crates/lumap-app/src/theme/primitives.rs, crates/lumap-app/src/theme/icons.rs, crates/lumap-app/src/editor/panels/widgets.rs, crates/lumap-app/src/editor/lab/progress.rs, crates/lumap-sources/src/live_input/camera/netcam_probe_rtsp.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** 29 attributes in production code allow `dead_code` (18 on 2026-12-20). They are of three kinds:
- 9 are for another system (`cfg_attr(not(windows), ...)` and the like, in `platform.rs`, `spout.rs` and `camera/ffmpeg.rs`). They are right and stay.
- 8 are `cfg_attr(not(test), ...)`: 7 say in `reason` which work waits on them (`generator/helpers.rs`, `room/hand_pen.rs`), one does not (`ghost_overlay.rs`, `point_on_wall`).
- 12 are bare. `theme/primitives.rs` has five: `ListItem` and `PropertyContent` with their `impl`s, which only `theme/tests.rs` names, and the tone `Info`. `theme/icons.rs` has one on the whole `Icon` enum. `panels/widgets.rs` has two on `term_goes_to` and `term_label`, which production code does name, so the allow may do nothing. `lab/progress.rs` (`record_stopped`) and `netcam_probe_rtsp.rs` (`looks_like_rtsp_head`, `format_options_request`) name functions found nowhere else in the crates. `xtask/src/shelf/thing.rs` has one on the field `film`.

**What to do.** For each of the 13 without a reason: delete the code if nothing calls it, with the tests that only test it; delete the allow if clippy does not need it; or keep it with a `reason` naming the task that will use it. For the `Icon` enum put the allow on the icons nobody draws, or delete those.

**Done looks like.** No `dead_code` allow in production code is without a reason, except the ones for another system, and the pull request lists what was deleted.

**How it is proved.** A search for `dead_code`, and `cargo clippy --workspace --all-targets --all-features -- -D warnings` is clean here and on CI's Windows and macOS jobs. If it is not certain that a thing is unused, look before deleting: `CONTRIBUTING.md`, "Wire it, or do not claim it".

Public items that nothing calls are not in this task: clippy cannot see them, and `xtask-finds-code-nothing-calls` does that.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** No check changes. It must be built before landing, since it deletes code.

## Docs & ADRs to update

- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.

Note (2026-12-22, worktree-agent-a73386711b8f98896): Written 2026-12-22, not built or run: see docs/plans/untested/dead-code-allows-say-why.md
