---
id: newcomer-reaches-first-light
title: Docs: every error says why, and the guide's words and card help cover this round's features
status: open
priority: 1
area: docs
files: [crates/lumap-app/src/editor/help_topics.rs, crates/lumap-session/src/state/live_checks.rs, crates/lumap-app/src/editor/panels/golive.rs, docs/reference/troubleshooting.md, docs/terms.json]
depends: []
added: 2026-12-22
---
The first part of the audit of 2026-12-22 is written: the welcome link, the README and the website lead
to "Light up my wall", and the guide says what F1 and ? do today (see the note at the end). Making F1
open the guide page for where you are is `help-f1-opens-the-page-you-are-on`, not this. This is what is
left, checked again in the code and the pages on 2026-12-22; nothing was run.

1. **Terms and card help.** `docs/terms.json` has Light up my wall, earlier version, Quiet hours, Room
   health and Friends are here, but no entry for Party now, the song strip, Fit all to scan or Try your
   hands. `CardHelp` in `crates/lumap-app/src/editor/help_topics.rs` still has its nine old cards, and
   none of this round's.
2. **"Why?" on every error.** Only the go-live lines have a link to troubleshooting (the `?` in
   `panels/golive.rs`, through `go_live_topic`). Errors in the status bar, the scan and the recorder have
   none.
3. **Missing troubleshooting entries.** `docs/reference/troubleshooting.md` has nothing on the party,
   notifications, quiet hours or Light up my wall, and no entry of its own for the companion.
4. **One missing go-live line.** The page's table lacks "... uncovered, guests will see it", with its
   Cover button (`screen_live_line` in `live_checks.rs`). The ambient sound line the audit missed is in
   the table now.

## UI/UX

- Every error a person can see ends with a link "Why?" that leads to its troubleshooting entry. It
  should work offline and never open over the projector; help links stay off during a live show, as now
  (`DISABLED_IN_SHOW_MODE`).
- Today the in-app help sheet holds only an address and a code to scan, and the guide itself opens in a
  browser. Showing the entry inside lumap is new work: decide that first.
- The link has a spoken name that says where it goes ("Why? Opens: No sound"), and Tab reaches it.

## Done looks like

The four names and this round's cards have terms and help that land on a page; every error a person can
see leads to an entry that exists; the go-live table has every line `live_checks.rs` can show. Proved by
the tests in `help_topics.rs` that resolve every term and card, a UI test that presses a "Why?" on a
status bar error, an xtask check (beside `cargo xtask check-docs`) that fails when an error on screen has
no entry, and `cargo xtask check-site-docs`.

Do it in this order, one change each: 1; then 3 and 4; then 2 with its check.

## Docs & ADRs to update

- `docs/reference/troubleshooting.md`, `docs/terms.json`, and `docs/ordinary-names.txt` where a name
  becomes a term; then `cargo xtask docs`.
- `CHANGELOG.md`.
- ADR: none expected.

Note (2026-12-22, worktree-agent-a043a93e6f800a268): Written 2026-12-22, not built or run: see docs/plans/untested/newcomer-reaches-first-light.md
