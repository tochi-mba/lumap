---
id: game-3d-projector-pose
title: Estimate and export projector 3D intrinsics and pose in Stage Kit
status: open
priority: 3
area: game
files: [crates/lumap-vision/src/correspondence.rs, crates/lumap-core/src/game.rs, examples/unity-starter/LumapStage.cs]
depends: []
added: 2026-12-10
---
Recover an approximate projector pinhole camera intrinsics matrix (FOV, optical center shift / lens offset) and camera-relative 3D pose from multi-plane room scan correspondences, and export it as optional `projector_3d` metadata in `stage.json` plus a `LumapStage` camera-sync helper so 3D Unity/Godot/Unreal games can project real depth illusions flush across room corners and doorways. Done: synthetic multi-plane pose calibration unit test in `lumap-vision` and `stage.json` round-trip test.
