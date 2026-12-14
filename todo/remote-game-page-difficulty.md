---
id: remote-game-page-difficulty
title: Pick Room Breaker's difficulty from the phone's game page
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/roles.rs, crates/lumap-control/assets/remote.js]
depends: []
added: 2026-12-14
---
Room Breaker now has a difficulty (/game/difficulty: chill, normal, arcade; Chill default) on the desktop game card only. The person holding the phone at a show is often the one who finds it too hard or too easy, but the phone's Game page (remote.js, thumb bar Left / Launch / Right, score and lives) has no way to change it, and roles.rs lets only the Full role set /game/... parameters. Wanted: a three-way Chill / Normal / Arcade switch on the Game page that sets /game/difficulty, the slim wire state (web/wire.rs) carrying the current difficulty so every phone shows it, and the Game and Guest roles allowed to set /game/difficulty alone (add it to each_role_sets_only_its_own_parameters). Done: a tests/remote fake-DOM test that tapping Arcade sends the patch, and the roles table test updated.
