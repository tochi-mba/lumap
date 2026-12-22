---
id: docs-rewrite-get-started-and-reference
title: Get started and Reference pages: check the rewritten pages, and mend the wrong words in the app
status: open
priority: 3
area: docs
files: [docs/ordinary-names.txt, docs/get-started/files.md, docs/get-started/top-bar.md, docs/get-started/wall-sim.md, docs/reference/osc.md, docs/reference/shortcuts.md, docs/reference/troubleshooting.md, crates/lumap-app/src/editor/panels/steps/osc_addresses.rs, crates/lumap-app/src/editor/panels/widgets.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/status_bar.rs]
depends: []
added: 2026-12-15
---
The pages are rewritten and not checked by the gates yet. What is left:

1. Delete two lines from `docs/ordinary-names.txt`: "Show on wall" and "Start with Windows". No page
   and no screen has them now, so `cargo xtask check-site-docs` fails until they go. Then run
   `cargo xtask docs` and the checks in
   `docs/plans/untested/docs-rewrite-get-started-and-reference.md`.
2. Words in the app that are wrong. `docs/reference/osc.md` and `docs/reference/shortcuts.md` are
   made from them, so change the code and run `cargo xtask reference`:
   - `/game/difficulty` in `panels/steps/osc_addresses.rs` says "How hard Room Breaker is"; it is for
     every built-in game. Say "How hard the game is".
   - The Game Mode rows in `panels/widgets.rs` say "Move paddle / ship" and "Launch ball / fire". No
     built-in game has a ship. Say "Move" and "Start or fire". The code also takes Up, Down, W, S and
     Enter: list them.
   - The coach text in `panels/shell.rs` says "Store cues (C)" and `panels/status_bar.rs` offers
     "C: Keep look", but `shortcuts.rs` has no `C` key. Add the key or take the words out.
   - One window has four names: "Practice wall" (the buttons), "Simulated Wall" (its title), "Wall
     Sim" (the shortcut list and the welcome screen) and "Close Mini-Window" (its right-click menu).
     Use "Practice wall" everywhere, then rename the page `docs/get-started/wall-sim.md` too.
   Keep the accessible names the tests click.
3. When decision D3 (`owner-decisions-2026-12-22`) is built, `M` and `R` change during a show: check
   `docs/reference/shortcuts.md` says so then.
4. `docs/get-started/files.md` is longer than the 1,200 words of `docs/STYLE.md`. If it is too much,
   move "One lumap at a time" and "The settings file" to a page of their own.

Done when: `cargo xtask check-docs` and `check-site-docs` pass, and somebody who has never used lumap
can say after reading files.md what a show file is and how to get an older one back.

Note (2026-12-22, worktree-agent-a87ee7e0dfc19b30d): Written 2026-12-22, not built or run: see docs/plans/untested/docs-rewrite-get-started-and-reference.md

## Docs & ADRs to update

- `docs/ordinary-names.txt`, `docs/reference/osc.md` and `docs/reference/shortcuts.md`: as above. Then
  `cargo xtask docs` for the site. No ADR.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run): both points still stand, with their places. 'How hard Room Breaker is' is in panels/steps/osc_addresses.rs 470; the setting reaches every built-in game (`GameKind::build`, core arcade/games.rs 225 to 239), and docs/interactive/game-mode.md 24 already says so. The same mistake is in two comments, lumap-control web/types.rs 301 and web/roles.rs 13. 'Move paddle / ship' and 'Launch ball / fire' are in panels/widgets.rs 276 and 277, the list docs/reference/shortcuts.md 67 is made from. These two on-screen lines are a small change that can land before the rest of this task.
