---
id: rcm-perform-cues-music-interactive-menus
title: The right-click menu items still missing in Perform and Interactive
status: open
priority: 3
area: perform
files: [crates/lumap-app/src/editor/panels/steps/control_menus.rs, crates/lumap-app/src/editor/panels/steps/companion_menu.rs, crates/lumap-app/src/editor/panels/steps/music_menus.rs, crates/lumap-app/src/editor/panels/steps/controller_menu.rs]
depends: []
added: 2026-12-13
---
The menus exist now (cue card, empty cue list, song, setlist show, last take, mapped MIDI
control, camera zone, controller card, companion face; see `ui_tests/perform_menu_tests.rs`).
What is left of the original ask:

- Camera zone menu: `Rename` (rename the zone id and the camera-learn keys that name it, one
  undo step) and `Test fire` (fire what is learned for the zone as if motion crossed it).
- Companion: a right-click menu on each dead-zone row (`Delete`, `Rename`) in
  `companion_ui.rs`'s dead-zone list (another worker owned that file during the first pass).
- Song menu: `Analyse beats` / `Rebuild cues on this track` for one song only. Today the show
  maker listens to every song together, so the menu offers "Listen to the songs again" and
  "Rebuild the cues to the music" for the whole music; a per-song listen needs
  `ShowMaker::listen` to take one track.
- Recording: deleting a take needs a confirm-first pattern for permanent file deletes (none
  exists yet); until then the menu only shows the take in its folder and copies its path.
- Controller card: per-controller roles (`Gameplay / Ambient Lamp / Off`) once several
  controllers with roles exist; today the menu sets the one lamp's tile.
