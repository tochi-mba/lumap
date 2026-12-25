---
id: docs-rewrite-ambient-interactive-pages
title: Rewrite the Interactive pages as tasks, move their developer parts out, and finish the Ambient pages with pictures and tried recipes
status: open
priority: 3
area: docs
files: [docs/interactive/phone-remote.md, docs/interactive/companion.md, docs/interactive/game-mode.md, docs/interactive/zones-and-gestures.md, docs/interactive/co-pilot.md, docs/interactive/audience-view.md, docs/developers/companion.md, docs/developers/game-kit.md, docs/ambient/automation-recipes.md, docs/terms.json, docs/ordinary-names.txt]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---
From the docs review of 2026-12-14. One of four rewrite tasks (Rig, Design, Ambient and
Interactive, Perform). It makes the pages easy to follow, to `docs/STYLE.md`.

The words of every page under `docs/ambient/` are written (see the note at the end). What is
left is below.

## Left: Interactive (docs/interactive/)

1. `phone-remote.md`: "Put the remote on your phone" (three steps and the QR picture), "Give
   someone a link that can only do X" (the roles table), "It will not connect" (network, VPN,
   firewall, the Remote network picker, the PIN), then one short section per tab. What plain
   HTTP cannot do on a phone (screen wake, hold to talk) is a Note. Its HTTP API moves to
   Developers with a link each way. Keep the heading "Bedside Nightstand Dock": Ambient links it.
2. `companion.md`: say first what the companion is for, then switch it on, choose where it may go,
   what a guest sees. Its first sentence was about 100 words of jargon at the review.
3. `game-mode.md`, with Room Breaker: play it, hand a guest the game pad link. It said "through the
   stage's one owner" at the review. Read `each-game.md`, `game-night.md`, `players.md`,
   `room-games.md` and `own-game.md` beside it, so that nothing is said twice.
4. `zones-and-gestures.md`: said everything twice and "on another step" at the review.
5. `co-pilot.md` ("Map canvas" at the review) and `audience-view.md`.

## Left: Developers (docs/developers/)

6. `companion.md` and `game-kit.md`: take the endpoints, SDKs, report formats and `stage.json` out
   of the user pages, with a link each way. No user page names an endpoint, an SDK file or a crate.

`docs/rig/controllers.md` is another writer's, and is no longer part of this task.

## Left: Ambient (docs/ambient/)

7. At least one picture a page, once `docs-screenshots-five-workspaces` has made them. No page has
   one now.
8. Build the three recipes of `automation-recipes.md` once in the app, as written, and put right
   what does not match. They were written from the source and never tried.
9. Read again the sentences that depend on `nobody-means-nobody`,
   `night-a-restart-does-not-wake-the-room`, `rooms-each-room-keeps-its-own` and
   `parts-of-the-day-cross-over` once those land. They are listed in
   `docs/plans/untested/docs-rewrite-ambient-interactive-pages.md`.
10. Take the stale names out of `docs/terms.json` (Re-fit) and `docs/ordinary-names.txt` (Ignore):
    the buttons are now *Put it back*, *Choose new places* and *Leave it where it is*. One sentence
    of `position-check.md` ("Older guides call these") is there only so that both files still pass
    the names check; take it out with them. Add the names the new pages would like to use.

Found while writing, each to become its own to-do if wanted: the "Night stand-up path light" rule
exists in the code (`add_night_standup_path_light_preset`) but no control in the app adds it.

## How to write them

- The how-to template: what you will have, "Before you start", numbered steps of one action, "You
  should see", "If it goes wrong" where every line ends in a next step. None over about 1,200 words.
- Every label is the exact label in the app: grep it in `crates/lumap-app/src/editor/panels/` before
  writing it. No app text changes in this task; a wrong word in the app becomes its own to-do.
- Mark what only shows with *Show technical details* on (the one switch quiet-screen-until-you-ask
  puts in place of Starter/Studio). Until that lands it is Studio mode: on 2026-12-22 the code still
  had Starter and Studio. Nothing on the Ambient cards is behind it.
- Names follow D10 ('Co-Pilot', 'companion', 'Wall apps', 'Room' is the physical room) and D1 ('Beam
  dimming').
- A page is changed in its Markdown, then `cargo xtask docs` rebuilds `site/`, and both are committed.
- Split when taken: the phone remote; the companion; games, zones, Co-Pilot and audience view.

## Docs & ADRs to update

- `docs/terms.json` for a new name, `site/` (`cargo xtask docs`), then `cargo xtask check-docs` and
  `cargo xtask check-site-docs`.
- `CHANGELOG.md`: the Ambient pages have their line; the Interactive pages need one.
- No ADR is expected.

Note (2026-12-22, worktree-agent-aaea1238d1eb9843c): Written 2026-12-22, not built or run: see docs/plans/untested/docs-rewrite-ambient-interactive-pages.md
