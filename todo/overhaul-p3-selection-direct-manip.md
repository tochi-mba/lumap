---
id: overhaul-p3-selection-direct-manip
title: Fix multi-select, invisible-layer click-through, surface snapping, Bezier & mask handles
status: open
priority: 2
area: map
files: [crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/handles.rs, crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/state/objects.rs]
depends: [overhaul-p3-scene-outliner-groups, overhaul-p0-mask-uv-coords]
added: 2026-12-12
---
Bring canvas manipulation up to MadMapper/Figma ergonomics across selection, snapping, Bezier, pan/zoom, and masks.

What & Why:
- `handles.rs:230-235,390` & `content.rs:845` do NOT skip `!s.visible`, trapping clicks behind hidden full-frame layers; no `Alt+click` behind-layer cycling; `extra_selected` cannot toggle-off primary, lacks Shift-range/Ctrl-toggle/Ctrl+A/marquee box, and is ignored by drag/nudge/align/duplicate/inspector.
- Plain drag inside a selected surface does nothing (must discover Shift-drag, which ignores snapping); `drag_stopped` (`handles.rs:312-315`) clears `active` handle, breaking arrow nudging; no snapping to other surfaces or snap guide lines; `"Edit on the wall"` never sets `handles.wall`; Bezier renders all 49 handles identically without moving tangents; `Precise` hides Bezier & `Curve patches` cols/rows are ignored post-convert; `Space` captures GO instead of pan; Wheel ignores trackpad `delta.x` & `Event::Zoom`; `crop_preview` (`inspectors.rs:539-561`) only drags 2 of 4 corners.

Changes:
1. Replace `selection` + `extra_selected` with `SelectionSet` supporting marquee box drag, `Ctrl/Cmd+click` toggle, `Shift+click` range, `Ctrl+A`, group transforms/nudges/aligns/inspectors, and **filtering out hidden surfaces + `Alt+click` occluded cycling**.
2. Enable plain body drag-move with snap guides, surface-to-surface + scan snapping (also passed to `outputs.rs`), persistent post-drag active handle + `Tab` corner cycling + `1-4` corner badges, square corner vs diamond tangent Bezier handles, `Space+drag` pan + pinch zoom (`Event::Zoom`) + `Shift+2` Zoom-to-selection, and 4-corner/edge `crop_preview`.
3. Add direct canvas mask outline selection, edge click-to-insert vertex, `Delete` active mask vertex (`len > 3`), and dashed feather ring preview.

Done looks like:
- `map_tests` verifying hidden layers don't intercept clicks/drops, `Alt+click` picks occluded layers, marquee multi-drag nudges symmetrically, surface-to-surface snap locks corners, and `crop_preview` drags all 4 corners.
