---
id: unity-starter-stage-v2-and-engine-shader-check
title: Regenerate the Unity example's stage.json as version 2 and compile the kit's shaders in the engines
status: open
priority: 3
area: game
files: [examples/unity-starter/stage.json, examples/godot-starter]
depends: []
added: 2026-12-14
---
examples/unity-starter/stage.json is still version 1 (it loads, LumapStage warns). Regenerate it with lumap export-stage --complete from the demo show. The URP, HDRP and Godot baked-warp shaders in the Complete Game Kit were written without the engines: open each starter in Unity (URP and HDRP) and Godot 4, fix what does not compile, and note the engine versions tried in docs/game-dev-kit.md.
