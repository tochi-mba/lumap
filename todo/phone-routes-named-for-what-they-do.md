---
id: phone-routes-named-for-what-they-do
title: The phone server's two batch files are named and grouped by what they answer
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/panel_routes.rs, crates/lumap-control/src/web/caller.rs, crates/lumap-control/src/web/device_routes.rs, crates/lumap-control/src/web/game_seat.rs, crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/routes.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** The route split is on the branch. The old batch modules have been replaced by the panel, device, caller and game-seat modules, with existing concerns moved to their own files.

**What remains.** Compare the tests and the moved handlers against the baseline and record the second review before closing this task.

**Done looks like.** No file, module or function in `crates/lumap-control` is named after a batch, and a search for `batch6` and `batch7` there finds nothing. Tests change only in the paths they import.

**How it is proved.** `cargo nextest run -p lumap-control --all-features` has the same tests, by number and name, before and after, and `git diff --color-moved` shows moved lines and paths only. Say both in the pull request.

`flight-register-web-and-jukebox` splits `web/mod.rs`; whoever goes second rebases.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** But this file decides who a caller is and what they may do, so it is built and has a second reviewer before landing (`CONTRIBUTING.md`, "Work done by agents").

## Docs & ADRs to update

- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- `CLAUDE.md`, Layout, `lumap-control`: the new file names if it lists the module.
- ADR: none expected.
