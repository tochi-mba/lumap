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
place, `assets/remote.js`. Needs: `remote-cannot-be-hung`'s worker threads. Risk and fallback: a
slow laptop: skip pictures when the frame takes over 14 ms, and one every 5 s in Eco. Done when: a
test taps the middle of a surface and the right fader opens; the show's frame time grows under 1
ms. Size: medium. Value 4. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, screens): A surface that shows a window of the computer (screens-cover-in-one-press) must be a dark card with its name in this picture, never its pixels.
