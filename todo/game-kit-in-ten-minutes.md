---
id: game-kit-in-ten-minutes
title: A game from Unity or Godot on your own wall in ten minutes, with the guide alone
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/state/game_input.rs, crates/lumap-session/src/stage_kit/packs.rs, crates/lumap-session/src/state/game_dev.rs, docs/developers/game-kit.md]
depends: []
added: 2026-12-15
---

Do it together with todo/engine-shader-compile-check.md, which needs the same two programs.

Done on 2026-12-15, without an engine: the scripts LumapSpout, LumapInput and LumapWarpOutput; LumapStage keeps its texture when the size changes; the guides name KlakSpout's registry and spout-gd; lumap sends the light and the hand on the stage's coordinates and every seated controller, says hello, and has the list 'Check my game'. docs/game-dev-kit.md lists the messages.

None of the scripts was compiled or run. What is left, each with the engine open:

- Follow the Unity guide on a new blank project (Unity 6, and 2022.3) and correct what does not work: KlakSpout's property names (captureMethod, sourceTexture, spoutName) are set by reflection in LumapSpout, and the input code has a branch for each input system.
- Follow the Godot guide on a new Godot 4 project with spout-gd, and write down the version that worked.
- Put a whole small project for each engine in the export, with a scene and the room's stage.json already inside, and for Unity a Packages/manifest.json with the registry in it.

Done when: somebody who did not write it gets a picture on the wall in ten minutes with the guide alone.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/game-kit.md` -- stage.json / starter kit schemas and workflow.
  - `docs/game-dev-kit.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/developers/unity.md` -- Unity Spout/stage integration guide.
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-game-kit-in-ten-minutes.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
