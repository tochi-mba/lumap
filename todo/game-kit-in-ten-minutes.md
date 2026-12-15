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
