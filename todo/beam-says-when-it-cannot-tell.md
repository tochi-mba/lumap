---
id: beam-says-when-it-cannot-tell
title: A place where nobody could have been seen is held dim, not lit in full
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/beam.rs, crates/lumap-session/src/beam_tests.rs, crates/lumap-vision/src/in_the_light.rs]
depends: [beam-over-the-window-dims-by-share, beam-light-comes-back-softly]
added: 2026-12-22
---
Today beam.rs `blocked` (line 162) lights in full whatever the picture does not show as different: also a place the camera does not see (`cells` is None), one too dark for a shadow to show, and one whose picture changes too much. `lumap_vision::in_the_light::judge` (written, no caller yet) tells these apart.

Wire it: `blocked` calls `judge` with `EmptyRoom { dimmest, brightest, black: &self.black }`, `&self.cells` and the same settings; `Seen::Somebody` goes to `Hold` as now; `Seen::CannotTell` is held at 30 % (the number D1 gives for a camera that cannot say).

Why not dark: a place held dark is one the camera cannot judge, so it would stay dark for ever. At 30 % a place with white on it reads 54 levels over black in a room of 200 and 20, and 36 are needed, so it clears by itself. With a weak projector (white less than 120 levels over black) it never clears: the card must say so. `Hold`'s dark always wins over the 30 %.

To decide by the lead first: a place out of the camera's view stays at 30 % always (today: full), and a show that changes fast is held at 30 % while it does. Both follow from the rule; both will be noticed. The step between 30 % and full must be eased (beam-light-comes-back-softly), or a show with beats steps with every beat.

**The rise must not undo itself** (second reading, worked out in a script). `shown` holds the dimming too, so when an empty place goes from 30 % to full, `judge` finds both in its window, answers `Changing`, and the place falls back to 30 %, for ever: about 2 falls a second at a lag of 0.1 s, one every 1.5 s at 0.64 s. A rise of 0.5 s or 2 s does not cure it; one of 5 s did. So a rise must be slow enough to stay under two margins of change in one window, or `Changing` that comes only from lumap's own rise must hold the level where it is and not drop it. The same goes for `Hold` letting go.

Done looks like: an empty room under a steady white reaches full once and stays there for 20 s, at lags of 0.1, 0.64 and 1.5 s; beam_tests drives `Judge::look` with a shadow under 8 % light, with a cut from black to white, and with a camera that sees half the picture: none of these places is let through over 30 %; an empty room under a steady white clears within the camera's lag plus 0.35 s; where today's raster is dark the new one is too, for every test there is.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
