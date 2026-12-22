---
id: allows-that-excuse-nothing-go
title: Allows for long functions and many arguments go where the lint would not fire
status: open
priority: 3
area: xtask
files: [clippy.toml, crates/lumap-app/src, crates/lumap-core/src, crates/lumap-session/src, crates/lumap-sources/src, crates/lumap-control/src]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** 89 attributes allow `too_many_arguments` (88 in production). `clippy.toml` lets a function have 8, and 55 of the 89 functions have 8 or fewer (50 have exactly 8), so 55 look like allows that excuse nothing. 165 attributes allow `too_many_lines` (128 in production); at least 12 of those functions look shorter than the lint's 100 lines. Both figures come from a script that reads the text; clippy's own word is what counts.

**What to do.** Turn each `allow` for these two lints into `expect` and run clippy: it reports `unfulfilled_lint_expectations` for each one that excuses nothing. Delete those. Leave the others as `#[expect(...)]`, which then reports itself on the day the function gets short enough. An `expect` that holds on one system only (code behind `cfg`) goes back to `allow` with a reason.

**Done looks like.** No allow for these two lints is left that clippy does not need. The numbers before and after are in the pull request.

**How it is proved.** `cargo clippy --workspace --all-targets --all-features -- -D warnings` is clean on Linux here and on CI's Windows and macOS jobs, since a function behind `cfg` is only seen there.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** No limit and no lint level changes. It still has to be built: only clippy can say which allows are needed.

## Docs & ADRs to update

- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- ADR: none expected.
