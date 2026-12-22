---
id: pointing-at-a-control-glows-on-the-wall
title: Pointing at a control glows its place on the wall, or the code for it goes
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/ghost_overlay.rs, crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/stage.rs]
depends: []
added: 2026-12-22
---
Seen by reading on 2026-12-22, not run. `PreviewRequest::on_wall` (`ghost_overlay.rs`) asks for the place a control changes to glow on the wall while the control is pointed at. Outside tests it is always `false`: `PressPreview::point` sets it so, and `point_on_wall`, the only thing that can set `true`, is built for tests only. So the `glow_at` calls behind `req.on_wall` in `canvas.rs` and `stage.rs` never run.

**What to do.** Choose one:
1. Wire it: say which controls glow on the wall, and let them ask. It puts light on the wall, so it is built, tested and reviewed before it lands, stays off in Show Mode and in blackout, and is tried on the rig.
2. Take it out: the field, `point_on_wall`, both blocks, and what the test checks of `on_wall`. The rest of that test (hover, focus, one take a frame) stays and uses `point`.

**Done looks like.** Either a UI test points at a real control and finds the glow, and finds none in Show Mode, or `on_wall` is gone from `PreviewRequest`.

**UI/UX.** With 1, the person sees on the wall what a control is about to change. With 2, nothing changes.

## Docs & ADRs to update

- With 1: `CHANGELOG.md`, `docs/reference/whats-new/0-16.md` and a `tryout/` card. With 2: none.
- ADR: none expected.
