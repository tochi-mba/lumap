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

What is wrong: **The Unity and Godot kit gives no picture when its guide is followed.** Seen in
the files; the engines themselves were not run.

- **Nothing to choose.** The guide says to set the Spout sender's Source Texture to the one
  `LumapStage` makes. That texture is made when the game starts
  (`examples/unity-starter/LumapStage.cs:148-228`), so it is not there to choose in the editor,
  and no script hands it over. If a texture was chosen and the room's size changes, it is released
  and replaced (`:222-228`) and the sender keeps a dead one.
- **The sample game stops on a new project.** `LumapRoomBreaker.cs:170`, `:183` and `:194` use
  Unity's old input. Current blank Unity projects are set to the new input package only ([Unity
  issue
  14960](https://issuetracker.unity.com/issues/14960/the-comunitytemplateurp-blank-and-comunitytemplatehdrp-blank-templates-have-active-input-handling-set-to-both)),
  and the old calls throw there. That they throw is from knowledge of Unity, not from a run.
- **The built-in warp never runs.** Unity calls `OnRenderImage` only on an object with a camera
  ([Unity
  manual](https://docs.unity.com/en-us/engine/current/script-reference/unityengine/monobehaviour/onrenderimage)).
  The guide puts `LumapStage` on an empty object (README step 2.4).
- **A torch points at the wrong place.** `/lumap/point/0` and `/lumap/hand/0` are places in the
  camera's picture (`live_camera.rs:141-160`). The built-in games get places on the wall, worked
  out with the scan (`game_input.rs:157`). The student gets neither the answer nor a warning, and
  no message when the light is gone.
- **Steps left out.** KlakSpout comes from its own registry, "Keijiro", which has to be added
  first ([KlakSpout](https://github.com/keijiro/KlakSpout)). Godot has no Spout of its own and the
  guide names no add-on. Neither kit has a scene that can simply be opened.
- **Old names.** The Unity guide says "4 Show" (lines 3, 32, 58) and "Setup -> Map" (line 7).
- **One nameless pad.** All phones arrive as one `/lumap/gamepad`. lumap's own seats and names
  never go out.

What does work: the export, the automatic rewrite of `stage.json`, the OSC list with its warning
about a port used twice, the feed's size and rate, and Godot's OSC, which needs no add-on. Fix: "A
game of yours on the wall in ten minutes".

The plan: A game of yours on the wall in ten minutes.

**What:** the kit for students, so that it runs at the first press of Play, with a list in lumap
that says what is working.
**Why the user would notice:** a student with Unity or Godot sees a ball on their own door the
same evening.
**How:**
- A whole small project for each engine, with a scene and the room's `stage.json` already inside
  the export.
- Unity: `LumapSpout.cs` finds the Spout sender on the camera and gives it the texture and the
  name at start and after each change of size; `LumapStage` keeps the texture's identity and only
  changes its size. `LumapInput.cs` works with both input systems (`ENABLE_INPUT_SYSTEM`). The
  baked warp moves to its own component for an output camera. A package manifest with the registry
  already in it.
- Godot: name spout-gd (MPL-2.0) and its version. The student downloads it; lumap does not ship
  it.
- OSC: `/lumap/stage/point/0 x y strength seen` and `/lumap/stage/hand/0 x y pinch seen`, on the
  wall's coordinates through `game_pointer_at`, with `seen 0` once when it is gone.
  `/lumap/player/<n>/{move,press,here,colour}` for every pad and phone in lumap's seats. The old
  messages stay.
- In lumap, "Check my game": Picture arriving, Right size, Right name, Game hears lumap (the
  scripts answer `/lumap/hello` with `/game/hello`), Controller reached. Each with one sentence on
  what to do.
- Put the names in the guides right ("4 Interactive").
**Files:** `examples/{unity,godot}-starter/`, `stage_kit/packs.rs`,
`lumap-app/src/editor/live_camera.rs`, `state/game_dev.rs`, `docs/game-dev-kit.md`. **Needs:** one
real run in each engine, together with `engine-shader-compile-check`.
**Risk and fallback:** engine versions move on: write down the two that were tried.
**Done when:** somebody who did not write it gets a picture on the wall in ten minutes with the
guide alone; tests check the new messages.
**Size:** medium. **Value:** 4. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
