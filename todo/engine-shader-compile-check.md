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
