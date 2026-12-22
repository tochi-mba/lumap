---
id: newcomer-reaches-first-light
title: Docs: the newcomer's first link, the README and the site all lead to Light up my wall
status: open
priority: 1
area: docs
files: [crates/lumap-app/src/editor/help_topics.rs, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-session/src/state/live_checks.rs, README.md, site/index.html, docs/get-started/first-light.md, docs/get-started/window.md, docs/reference/troubleshooting.md, docs/terms.json]
depends: []
added: 2026-12-22
---
The guide pages are written (2026-12-22): `docs/get-started/first-light.md`, `window.md`,
`top-bar.md` and `docs/reference/troubleshooting.md` lead to "Light up my wall", say what F1 does
today, and have entries for first light, party, notifications, quiet hours and the companion, and the
go-live lines that were missing. README.md and site/index.html already lead with it. What is left is
in the app.

1. The welcome link. "New here? Follow the first show" (`crates/lumap-app/src/editor/panels/start.rs`)
   and "Open the first-show tutorial" in the command palette open `FIRST_SHOW_TARGET`
   (`crates/lumap-app/src/editor/help_topics.rs`), which is still
   `get-started/window.md#the-welcome-screen`. Make it `get-started/first-light.md`. The page they
   land on now starts with Light up my wall, so nobody is lost meanwhile. A UI test clicks the button
   and the help sheet shows the first-light page.
2. F1 and ?. The lead decided: F1 opens the page's help outside a show and lists the live keys
   during one. Today both only toggle the shortcuts list (`crates/lumap-app/src/editor/shortcuts.rs`),
   and `window.md`, "Built-in help", says so: change that paragraph in the same commit. A test for
   what F1 does.
3. Terms and card help for this round: `docs/terms.json` has no entry for Party now, the song strip,
   Fit all to scan, Try your hands and the rest the audit counted; card help covers nine older cards.
4. "Why?" beside every error a person can see (status bar, scan, recorder, go-live): a link that opens
   the troubleshooting entry in the app's own help sheet, not a browser, so it works offline. Its
   spoken name says where it goes ("Why? Opens: No sound") and Tab reaches it. Help stays disabled
   during a show and never opens on the projector. An xtask check beside `cargo xtask check-docs`
   fails when an on-screen error has no entry. `go_live_topic` can send the party, notification and
   quiet-hours lines to the new headings.
5. The Light page of first light promises less than it did: when `editor_monitor` is not known,
   lumap takes the first display as its own. If the app is made certain, the page can say so again.

Done looks like: the tests in 1 and 2 pass, the check in 4 is in `cargo xtask ci`, and
`cargo xtask check-site-docs` is green.

Split when taken: 1 with 2; 3; 4.

## Docs & ADRs to update

- `docs/get-started/window.md` (Built-in help) with 2; `docs/terms.json` and
  `docs/ordinary-names.txt` with 3; `docs/reference/troubleshooting.md` with 4; then
  `cargo xtask docs`. `CHANGELOG.md`.
- Architecture Decision Record: none expected.

Note (2026-12-22, worktree-agent-aa0b0ad8e170f1f7f): Written 2026-12-22, not built or run: see docs/plans/untested/newcomer-reaches-first-light.md
