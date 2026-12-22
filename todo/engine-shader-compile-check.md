---
id: engine-shader-compile-check
title: Compile the engine shaders in Unity (Built-in, URP, HDRP) and Godot 4
status: open
priority: 3
area: game
files: [examples/unity-starter/LumapBakedWarp.shader, examples/unity-starter/urp/LumapBakedWarpURP.shader, examples/unity-starter/hdrp/LumapBakedWarpHDRP.shader, examples/godot-starter/lumap_baked_warp.gdshader]
depends: []
added: 2026-12-14
---

The baked-warp shaders were only read, never compiled: no Unity, Godot, dxc, fxc or glslang was available. Open each in its engine (Unity 2022.3 with the Built-in pipeline, URP 14 Full Screen Pass Renderer Feature, HDRP 14 Fullscreen Custom Pass; Godot 4.2+ canvas_item on a TextureRect), with a Complete Game Kit export of the atelier show, and check: it compiles with no warnings; the picture lands where lumap's own output puts it (compare with lumap render); the 16-bit warp is not filtered (point sampling). Note in docs/game-dev-kit.md which engine versions were checked. Done: each shader compiled and seen on a projector or a screenshot.

Added 2026-12-22 (to-do review).

This needs Unity, Godot and a person: no agent in a container can do it, and nobody has
claimed otherwise. Until then the game kit's page must say plainly "written, not compiled"
for each engine (`docs/developers/game-kit.md`, `docs/developers/unity.md`; the old path
`docs/game-dev-kit.md` in the text above still exists but the guide uses the developers page).

No UI: nothing a person sees in lumap changes. What a game developer sees is the table of
engine versions checked, with the date, and a fix to any shader that did not compile.

Done looks like, added: a table on the developers' page (engine, version, pipeline, compiled
yes or no, picture compared with `lumap render` yes or no, date); a `tryout/` card for the
projector part; any change to a shader keeps the kit's export test green
(`crates/lumap-session/src/stage_kit/mod.rs` reads the exported files).

## Docs & ADRs to update

- User documentation pages:
  - `docs/game-dev-kit.md` -- already named in task; update behavior and examples to match final code.
  - `docs/developers/game-kit.md` -- stage.json / starter kit schemas and workflow.
  - `docs/developers/unity.md` -- Unity Spout/stage integration guide.
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
