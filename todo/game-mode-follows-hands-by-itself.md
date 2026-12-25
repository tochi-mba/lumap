---
id: game-mode-follows-hands-by-itself
title: Game Mode alone does not follow hands, though its tick box says so
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/live_hands.rs]
depends: []
added: 2026-12-22
---
Found while writing the TouchDesigner starter (2026-12-22): with Game Mode on and nothing else that needs hands, the hands are not followed, so nothing is sent to an engine. The tick box in the game kit promises it.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** somebody makes a game in Unity, Godot or TouchDesigner, turns Game Mode on, and expects their game to get the hands the camera sees, because the kit says it "brings the beat, hands and controllers in" (crates/lumap-app/src/editor/panels/steps/game_kit.rs, the TouchDesigner hint) and the card has `Send what the camera sees to the game (OSC)` (`STREAM_VISION` in panels/steps/game.rs). Today hands are followed only when something else asked for them (Try your hands, a hand rule, a built-in game), so with Game Mode alone nothing is sent. Game Mode with that box ticked must itself be a reason to follow hands.

**Where it lives:** who wants hands is decided in crates/lumap-app/src/editor/live_hands.rs (`end_unwatched_hands`, `set_the_camera_for_hands`, `only_trying`); what goes out is in crates/lumap-app/src/editor/live_camera_osc.rs. No function named `wants_hands` or `needs_hands` was found by grep: read `end_unwatched_hands` to find the list of reasons.

**UI/UX:**
- No new control. The box that exists does what it says.
- Beside the box, one line of state so the maker knows: "Following hands" or the reason it is not: "The camera is off", "No camera", "Hands cannot be followed with this camera", each with the button that fixes it (`Turn the camera on again`).
- Turning Game Mode or the box off stops following hands, unless something else still wants them, so the camera's light and work end when the person expects.
- Live show: a game's hands never start Blackout or a recording (see todo/hands-off-switch-while-live.md); this change only sends them out.

**Done looks like:** a test through the app's real frame with a fake camera: Game Mode on, the box ticked, nothing else on; a hand in the picture; an OSC listener on the port gets the hand's message. The same with the box unticked gets nothing. docs/developers/game-kit.md says when hands are sent. CHANGELOG.md, under fixes: "A game on Game Mode now gets the hands the camera sees without anything else switched on."

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, crew4-game-mode-follows-hands-by-itself): Written 2026-12-22, not built or run: see docs/plans/untested/game-mode-follows-hands-by-itself.md
