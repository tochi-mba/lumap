---
id: app-endless-canvas
title: Endless canvas: draw on the wall and zoom in for ever with two hands
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room/hand_pen.rs, crates/lumap-vision/src/gestures.rs]
depends: [wall-apps-a-third-kind, hands-no-false-signs-in-a-full-room]
added: 2026-12-22
---
Owner's idea 2026-12-22: like the infinite-zoom paintings, 'use their hands to zoom in and out like Tony Stark'. The first Wall app. One hand draws (builds on hand paint); two hands moved apart or together zoom about the point between them; one open hand drags. Strokes are kept as vectors in a tree of tiles so any spot can be zoomed into and drawn in without end, and zooming out leaves it a small detail; line width follows the zoom at which it was drawn. It works with a mouse and with the phone remote as well, for a room with no camera. Saved with the show; later, 'play the dive' films the zoom from the outermost to the deepest stroke, a dive landing on each bar. Needs hands that do not misfire (fists while talking about 9 %, setting a thing down about 7 % at the last measure), so zoom takes two hands seen for 0.3 s and eases; never one frame. Done: a test draws at three depths 2^40 apart with no loss of precision (positions are per tile, never one f32), a UI test zooms with two fake hands, the frame time stays in the budget with 50,000 strokes, and a film of it is rated 4.7 or better.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it will live (checked by grep): there is no wall-app code yet; it waits for
`wall-apps-a-third-kind` (the kind, its Library filter and words) and
`hands-no-false-signs-in-a-full-room`. Hand paint, which it builds on, is
`crates/lumap-session/src/room/hand_pen.rs` and `crates/lumap-vision/src/paint/`; the hand
gestures are `crates/lumap-vision/src/gestures.rs`; Library tiles and filters are in
`crates/lumap-app/src/editor/panels/steps/content_features.rs`; the phone page is
`crates/lumap-control/assets/remote.js`. Put the canvas itself (tiles, strokes, zoom) in a
new pure module in `lumap-core`, with no camera in it, so it can be tested alone.

On a real bedroom wall: the wall is dark and stays mostly dark. Lines glow where you drew
them. Move two hands apart and the drawing grows from the point between them until one
stroke fills the wall and there is clean dark to draw in again. Zoom out and the whole
evening's drawing is a small mark.

How it starts and ends: click its tile; the wall shows a dim hint for 5 s ("One hand draws.
Two hands zoom. Open hand moves.") and then only the drawing. It ends when another tile is
put on that surface or the app is stopped; the drawing is kept with the show and is there
next time.

Done looks like, added to the above:
- The film and its rating need the owner and the rig: that part is a try-out card, never a
  claim by an agent.
- "In the budget" means 8 ms a frame at 1920x1080 with 50,000 strokes, most of them far
  smaller than a pixel: measured by a test that draws 300 frames and fails over the budget
  on CI's machine with a stated allowance, and by the status line's frame time on the show
  laptop, written in the pull request.
- A test that a zoom needs two hands seen for 0.3 s: one frame of two hands does nothing.
- A test that the drawing survives save, close and open, byte for byte.
- A UI test draws with the mouse and zooms with the wheel; a remote test in `tests/remote/`
  draws from the phone page.

UI/UX:
- Where: Design, **Library**, under the Wall apps filter, tile name **Endless canvas**. Tile
  picture: a spiral of lines that gets smaller toward the middle, on dark. Ctrl+K finds
  "Endless canvas".
- With no camera: the card says "No camera: draw with the mouse or your phone" and it
  works. Mouse: drag draws, wheel zooms about the pointer, right-drag moves. Phone remote:
  one finger draws, two fingers zoom and move.
- With a camera but hands not seen: the card says "Hold a hand up, flat, in the camera's
  view" and shows the camera's picture with the hand marked.
- Controls on its card, each named: *Colour*, *Line width*, *Undo stroke* (Ctrl+Z works
  too), *Back to the start* (zooms out to the first stroke, eased over 2 s), *Clear
  everything*. *Clear everything* asks "Rub out the whole drawing?" with *Rub it out* and
  *Keep it*, and is still one undo.
- For an expert: the zoom depth is shown as a number on the card ("Depth 37"), and there
  are OSC addresses for zoom, pan and clear, listed in `docs/reference/osc.md`.
- Mistakes: a misread fist while talking must not zoom (the 0.3 s rule and easing); if the
  drawing is lost off-screen, *Back to the start* is always there and the wall shows a
  small arrow toward the nearest stroke.
- Several people: with `a-colour-for-everyone` each hand keeps its colour; without it, one
  hand draws.
- In a show: it can be a cue's content; no card, hint or camera picture is ever on the
  projector. Blackout hides it and drawing is not taken while blacked out.
- Safety: zoom is eased and never faster than doubling in half a second, so the wall does
  not rush at a person; no full white (strokes are capped below white); no flashing.
- Music: line glow breathes a little with the bar when a song plays; off by a switch.
- Guide: a new page `docs/interactive/endless-canvas.md` in `docs/nav.json`; CHANGELOG.

Split when taken: 1. the canvas in core: tiles, strokes, zoom to any depth, save and load,
the precision test; 2. the tile and card, mouse and wheel, drawn on the wall, the frame-time
test; 3. hands: draw, two-hand zoom, open-hand drag; 4. the phone page; 5. "play the dive"
(a task of its own, later).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided: the name 'Wall apps' is settled; the helper in the editor is 'Co-Pilot', the character in the room is 'companion'.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 5: 'Tony Stark' is the owner's words in the brief only; keep the name off every screen and page.

Note (2026-12-22, worktree-agent-ae93f7bfb1d03bb6d): Written 2026-12-22, not built or run: see docs/plans/untested/app-endless-canvas.md

Note (2026-12-22, worktree-agent-ae93f7bfb1d03bb6d): Written so far is only the drawing and its hands in crates/lumap-session/src/room/hand_pen/; the app cannot reach it. Left: the tile, card and cue (wait for wall-apps-a-third-kind); telling one person's hands from two people's (waits for hands-no-false-signs-in-a-full-room); saving, undo and clear, the 50,000-stroke frame time, the arrow, mouse, phone page and guide (wait for nobody).
