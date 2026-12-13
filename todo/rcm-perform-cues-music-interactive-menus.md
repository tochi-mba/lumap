---
id: rcm-perform-cues-music-interactive-menus
title: Polish Perform Cue List RCM and add right-click menus for Music tracks, Playlists, Recordings, Controllers, and Companion
status: open
priority: 3
area: perform
files: [crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/music.rs, crates/lumap-app/src/editor/panels/steps/game.rs, crates/lumap-app/src/editor/panels/steps/companion.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs]
depends: []
added: 2026-12-13
---
Complete right-click coverage across the Perform and Interactive workspaces so live show operators never hunt for small icon buttons.

What & Why:
- Perform's cue list already has a basic RCM, while Music tracks/bars, Playlists, Recordings, Interactive Gamepad cards, Companion dead zones/avatars, Camera Zones, and MIDI/OSC binding rows lack right-click actions.

Changes:
1. Perform Cue List RCM polish (`show.rs`): add `Quick fade -> Cut (0s) / 1s / 2s / 5s`, `Toggle follow-on auto-advance`, `Duplicate cue`, and empty cue-list RCM (`+ Capture current state as cue`, `Auto-build show from song`).
2. Music, Playlist & Recordings (`music.rs`, `show.rs`): right-click any song/playlist item (`Preview track`, `Analyse beats`, `Rebuild cues on this track`, `Move up/down`, `Remove`) and any recording (`Open folder`, `Delete`).
3. Interactive Workspace RCMs (`game.rs`, `companion.rs`, `controllers.rs`):
   - Controller card RCM: `Role -> Gameplay / Ambient Lamp / Off`, `Locate with camera beacon`, `Test short rumble`, `Test flash`, `Turn off lightbar`.
   - Camera Zone & MIDI/OSC mapping row RCM: `Rename`, `Reset sensitivity`, `Test fire`, `Delete mapping`.
   - AI Companion preview/dead-zone RCM: `Clear avatar`, `Pick new avatar...`, `Export SDK bundle`, `Toggle live camera share`.

Done looks like:
- `egui_kittest` coverage confirms cue quick-fade RCM, music track RCM, controller test/role RCM, and mapping row delete RCM work cleanly end-to-end.
