---
id: scan-finder-first-aid
title: Found surfaces are few, clean and not doubled
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-vision/src/facets/mod.rs, crates/lumap-vision/src/features/shapes.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/follow.rs, crates/lumap-app/src/editor/wall.rs, crates/lumap-app/src/editor/canvas_dock.rs, .claude/skills/lumap-show/references/fitting.md]
depends: []
added: 2026-12-15
---
Small and needs nothing. It also makes the fallback that every later stage falls back on.

The plan: First aid for today's finder.

What: Seven small repairs that help this month, before any of the above exists.
Why: The faults listed at the end. Today's finder also stays as everyone's fallback, so it should
not offer rubbish.
How:
1. Refuse outlines that still have over 12 corners after `refine_polygon`, and show "found 3"
   honestly rather than 12 with 9 unusable.
2. Trace on `camera.png` and carry the result over by the scan's map. Never on `photo.png`.
3. Ship `refine_polygon`, `refine_circle` and `edge_support` instead of testing them only.
4. Drop doubles (overlap 0.8 or more) before cutting to 12.
5. "Add as separate surfaces" becomes the main button, and skips what is too shallow. "Combine
   into one" moves to the menu.
6. Rename `flatness` to `seen`, which is what it is, and measure flatness from the readings'
   plane.
7. Store a camera quad in `FaceAnchor.camera_quad`.
Files: `crates/lumap-vision/src/{find,facets}/mod.rs`, `features/shapes.rs`;
`crates/lumap-session/src/{scan/data,follow}.rs`;
`crates/lumap-app/src/editor/{wall,canvas_dock}.rs`.
Needs: nothing.
Risk and fallback: fewer suggestions, perhaps none in a hard room: then show the wand and the
straight screen, which exist.
Done when: on the studio's box room no suggestion has over 12 corners, none doubles another, and
each true face is met at 0.8 or better. On the wall: every dashed outline looks like a thing.
Size: small. Value: 3. Sure: 5.

---

The faults:

- **Suggestions are ragged.** [scan] 46 of the 48 top suggestions are outlines of 63 to 418
  points. Nobody would accept one.
- **It traces the wrong picture.** [code][doc] The finder runs on `photo.png`, the room resampled
  to the projector's eye, whose edges are 5 to 15 px jagged. `fitting.md` says never to trace on
  it. `camera.png`, the real photo, lies beside it.
- **"Flat" does not mean flat.** [code] In `facets/mod.rs`, `flatness` is the share of pixels that
  have a reading. A face is a patch of one colour step (18 levels wide), so a shadow splits a
  wall, and a white door on a white wall disappears.
- **No comparison between suggestions.** [code] Nothing removes doubles, checks overlap, or knows
  that a panel is in a door.
- **Better tools are on the shelf.** [code] `features/shapes.rs` has `refine_polygon`,
  `refine_circle` and `edge_support`, written and tested, but compiled for tests only.
- **`FaceAnchor.camera_quad` holds the wrong thing.** [code] It is documented as camera space;
  `follow.rs` line 403 stores the projector's quad in it.
- **The main button joins everything.** [code] The strip's main button is "Combine into one
  surface": one box round all twelve. "Add as separate surfaces" adds even those the scan has
  marked too shallow to map.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
