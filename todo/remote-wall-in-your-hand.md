---
id: remote-wall-in-your-hand
title: The wall in your hand: a small live picture, tap a surface for its controls
status: open
priority: 2
area: remote
files: [crates/lumap-app/src/editor/lab/drawn.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-control/assets/remote.js]
depends: []
added: 2026-12-15
---
The plan: The wall in your hand.

What: the phone shows a small live picture of what lumap sends to the wall. Tap a surface to get
its fader, its look and its on/off. Plain names, not a long list of ids. Why the user would
notice: they see which fader is the bookcase, from the kitchen too. How: once a second while a
Home or Guest page is open, draw the output scene at 384 px wide on a worker with the software
renderer the lab already uses (`lab/drawn.rs`), as JPEG; `GET /api/wall.jpg?v=<n>` on a worker
thread; the `patch` event says when a new one exists. The state gets each surface's outline, so
the page finds what was tapped. It is lumap's own picture, never the camera, so nobody's face is
in it, and the page says "What lumap is showing". Files: a new `web/wall.rs`,
`web/{wire,routes}.rs`, `crates/lumap-app/src/editor/frame.rs`, `lab/drawn.rs` moved to a shared
place, `assets/remote.js`. Needs: `remote-cannot-be-hung` (not on the list: done or renamed)'s worker threads. Risk and fallback: a
slow laptop: skip pictures when the frame takes over 14 ms, and one every 5 s in Eco. Done when: a
test taps the middle of a surface and the right fader opens; the show's frame time grows under 1
ms. Size: medium. Value 4. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, screens): A surface that shows a window of the computer (screens-cover-in-one-press) must be a dark card with its name in this picture, never its pixels.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the software picture the lab draws is
`crates/lumap-app/src/editor/lab/drawn.rs`; the phone already has an "On the wall" item list
(`crates/lumap-control/src/web/wall_types.rs`, `POST /api/wall/item/action`,
`assets/remote-wall.js`, `tests/remote/wall-menu.test.mjs`): build on it, do not add a second
list. `web/wall.rs` and `GET /api/wall.jpg` do not exist yet.

UI/UX:
- Where: the first tab for Full, Show and Room phones (Home, when `remote-sofa-page` exists;
  the Show tab until then), above the item list. Under the picture, always: "What lumap is
  showing".
- Tap a surface: its outline lights on the picture and a card opens under it with the
  surface's plain name ("Bookcase"), an on/off switch, a brightness slider and its look. Tap
  elsewhere or "Close" to shut it. A tap on nothing does nothing.
- Small or overlapping surfaces: a tap takes the smallest one under the finger; the card has
  "Not this one? Next" to step through the others there.
- The picture is not the only way: the same surfaces are in the list below, by name, for a
  screen reader and for fat fingers. Each outline has an `aria-label` with its name.
- States in words under the picture: "Updating..." is never shown; when the picture is older
  than 10 s it says "Picture from 20 s ago"; when lumap is unreachable, "Lost the wall's
  computer. Reconnecting."
- Blackout: the picture is black with "The wall is blacked out" over it.
- A surface that shows a window of the computer is a dark card with its name, never its pixels
  (the note of 2026-12-15). The camera's picture is never sent.
- A Guest gets the picture without the controls (see `remote-guest-page-worth-scanning`).
- Cost: the picture is drawn on a worker, at most once a second, skipped when a frame takes
  over 14 ms, once every 5 s in Eco. Measure the show's frame time with a phone watching and
  without (the lab state reports `fps` and costs,
  `crates/lumap-app/src/editor/lab/images/mod.rs`); the rise stays under 1 ms.
- Guide: `docs/interactive/phone-remote.md`; CHANGELOG line.

Done looks like, by the real way in: the task's test (a tap in the middle of a surface opens
the right fader), an HTTP test that `/api/wall.jpg` needs a role and never returns a screen
surface's pixels, a page test for "Next" on overlapping surfaces, and the frame-time figure.

Split when taken: 1. the picture route on a worker, with the cost measured; 2. outlines in the
wire state and tap-to-control on the page.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-remote-wall-in-your-hand.md -- document permission/privacy tier boundaries, external helper / secret handling, and local-only/SSRF invariants.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U10: the phone has an 'On the wall' map already (crates/lumap-control/assets/remote-wall.js); this to-do adds the live picture to it and builds no second map.
