---
id: vision-ir-reflective-wand-and-object-markers
title: Track battery-free retro-reflective dots and IR LED pointers in the dark via Night Vision cameras
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/paint/light.rs, crates/lumap-vision/src/wand.rs, crates/lumap-vision/src/spots.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/live_camera_osc.rs]
depends: [camera-ir-night-vision-detection-and-role]
added: 2026-12-18
---

When an IR Night Vision camera (`ZC_M11_*`, IP cam) shines its built-in infrared LEDs into a dark bedroom, any tiny strip of cheap retro-reflective tape (or a hidden 940nm/850nm IR LED on a TV remote / DIY wand / coffee coaster) reflects near-100% pure white right back into the camera sensor -- glowing like a tiny star even against pitch-black walls and invisible to human eyes!

Turn that physics into a battery-free dark-room pointer and physical-object anchor system:

1. High-contrast IR hotspot / retro-reflective marker tracker (`paint/light.rs`, `wand.rs`, `spots.rs`):
   - Add an IR hotspot detector tuned for small compact saturated-luma blobs (`area` bounds, high circularity/compactness, sub-pixel weighted centroiding, strict rejection of large flat projector areas or IR reflections off walls).
   - Distinguish:
     * **Moving IR / Retro-Reflective Wand** -> routes directly into `/lumap/point/0` Vision OSC, Light-Paint trails, Bedside Ray-Pointing, Grab & Snap, and Room Breaker paddle/laser! No visible laser pointer or bright phone flashlight blinding anyone in bed!
     * **Stationary Retro-Reflective Object Anchors** -> optional tiny sticker under a guitar neck, coffee mug coaster, or doorway frame so lumap re-recognizes movable physical props and snaps halo/widget anchors onto them in total darkness (`"IR Marker Anchor"`).

2. Calm UI integration (`live_camera.rs` / `live_camera_osc.rs`):
   - Under interactive Camera / Pointer modes, list **`IR reflective / IR LED wand`** cleanly when an active camera supports `IR Night Vision`, showing live tracking confidence and threshold slider (`Threshold: Low / Medium / Pinpoint`).
   - Emit clean `/lumap/point/0` & `/lumap/marker/<id>` OSC messages automatically so Unity/Godot/Spout devs get zero-effort dark-room IR wand & prop tracking too!

3. Tests & invariants:
   - Synthetic monochrome IR frame tests verifying sub-pixel centroid accuracy (`< 0.5 px`), stationary marker anchor persistence, moving IR wand trail routing to `/lumap/point/0`, and rejection of wide projected rectangles / background noise. Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only.

Done: Users with an IR camera can aim or move retro-reflective stickers / IR LED wands in pitch darkness (invisible to eyes, battery-free for tape) to point, paint, trigger bedside controls, anchor props, and play room games via `/lumap/point/0`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/hands.md` -- document IR reflective / IR LED wand mode beside torch/laser pointing.
  - `docs/interactive/zones-and-gestures.md` -- note stationary IR reflective stickers as low-light physical triggers/anchors.
  - `docs/developers/game-kit.md` -- document `/lumap/point/0` & `/lumap/marker/<id>` OSC availability from IR pointers.
  - `docs/reference/osc.md` -- verify auto-generated OSC address table stays in sync if `/lumap/marker/<id>` is added.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new UI labels (`"IR reflective wand"` etc.).
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious marker ID / OSC wire format trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry.
  - Add a rig `tryout/` card for testing reflective tape / IR TV remote pointing with `ZC_M11_*`.
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
