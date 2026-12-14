---
id: rcm-perform-cues-music-interactive-menus
title: The right-click menu items still missing in Perform and Interactive
status: open
priority: 3
area: perform
files: [crates/lumap-app/src/editor/panels/steps/music_menus.rs, crates/lumap-app/src/editor/panels/steps/controller_menu.rs]
depends: []
added: 2026-12-13
---
The menus exist now (cue card, empty cue list, song, setlist show, last take, mapped MIDI
control, camera zone with Rename and Test fire, controller card, companion face, each companion
dead zone with Rename and Delete; see `ui_tests/perform_menu_tests.rs` and
`camera_tests::a_zones_menu_test_fires_it_and_renames_it_with_its_ties`). The song menu has
"Listen to this song again" (`ShowMaker::listen_one`: that song heard afresh, the others from
the kept beatmap, then the show made again). What is left of the original ask:

- Song menu: `Rebuild cues on this track` for one song only. The show maker
  (`lumap_core::autoshow`) builds the whole cue list from the whole score; rebuilding only the
  cues inside one song's stretch of the timeline needs autoshow to make and replace one
  segment's cues while keeping the others (and the user's own) as they are.
- Recording: deleting a take needs a confirm-first pattern for permanent file deletes (none
  exists yet); until then the menu only shows the take in its folder and copies its path.
- Controller card: per-controller roles (`Gameplay / Ambient Lamp / Off`) once several
  controllers with roles exist; today the menu sets the one lamp's tile.
