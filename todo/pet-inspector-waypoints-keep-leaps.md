---
id: pet-inspector-waypoints-keep-leaps
title: Mote inspector's + Waypoint, remove and Reset path keep the ledge joins right
status: open
priority: 3
area: companion
files: [crates/lumap-app/src/editor/panels/steps/pet_illusion_ui.rs, crates/lumap-core/src/pet.rs]
depends: []
added: 2026-12-14
---
PetConfig.gaps (set by Roam every ledge) marks the stretches Mote leaps across, by waypoint index. pet_waypoints_ui in pet_illusion_ui.rs edits next.path directly: path.remove(i) leaves the gap indices after i pointing one stretch too far (Mote then leaps along a ledge and walks through the air), and Reset path (path.clear()) leaves stale gaps that come back once new waypoints are added. Use PetConfig::remove_waypoint / insert_waypoint (they shift the joins) and clear gaps with the path on Reset. Done: a UI test in ui_tests/residents_tests.rs that roams two ledges, removes the first waypoint in the inspector and finds cfg.gaps shifted by one, and that Reset path leaves cfg.gaps empty.
