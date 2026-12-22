---
id: phone-routes-named-for-what-they-do
title: The phone server's two batch files are named and grouped by what they answer
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/batch6_routes.rs, crates/lumap-control/src/web/batch7_routes.rs, crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/routes.rs]
depends: []
added: 2026-12-22
---
Split out of `lints-and-splits-mean-something` on 2026-12-22; counted by script over the tracked `.rs` files then, nothing was built or run.

**What is true today.** Two files in `crates/lumap-control/src/web/` are named after the delivery they came in, so nobody can guess what is in them:
- `batch7_routes.rs` (582 lines) holds who is calling (`presented_tokens`, `resolve_caller`, `resolve_caller_at`, `mcp_key_profile`), pairing and the known phones, upload of a cast, the companion's MCP route, game seats, the crowd's vote, the party stamp and the icon files.
- `batch6_routes.rs` (244 lines) holds the bedside dock, palette, sketch, sound and shortcut routes, the privacy switch and the game join answer.

**What to do.** Move each group into the module that already owns it where there is one (`auth.rs`, `phones.rs`, `cast.rs`, `crowd.rs`, `dock.rs`, `assets.rs`, `mcp_route.rs`), and into a new file named after its concern where there is not (who is calling; game seats and joining; shortcuts). Keep each under 1000 lines: `mod.rs` is at 999. Rename `parse_batch6_route` and `parse_batch7_route` to match. Move only: no rule, order of checks, message or status code changes.

**Done looks like.** No file, module or function in `crates/lumap-control` is named after a batch, and a search for `batch6` and `batch7` there finds nothing. Tests change only in the paths they import.

**How it is proved.** `cargo nextest run -p lumap-control --all-features` has the same tests, by number and name, before and after, and `git diff --color-moved` shows moved lines and paths only. Say both in the pull request.

`flight-register-web-and-jukebox` splits `web/mod.rs`; whoever goes second rebases.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Gate work: no.** But this file decides who a caller is and what they may do, so it is built and has a second reviewer before landing (`CONTRIBUTING.md`, "Work done by agents").

## Docs & ADRs to update

- `CHANGELOG.md`: no line, a person using lumap notices nothing.
- `CLAUDE.md`, Layout, `lumap-control`: the new file names if it lists the module.
- ADR: none expected.
