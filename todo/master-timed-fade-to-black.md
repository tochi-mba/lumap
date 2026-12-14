---
id: master-timed-fade-to-black
title: Timed Master fade to black (and back) from the Master and Blackout right-click menus
status: open
priority: 3
area: controls
files: [crates/lumap-app/src/editor/panels/param_menu.rs, crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-14
---
The right-click menus on Master and on the top bar's Blackout offer 'Master to 0% (black)', which is instant: there is no timed ramp for /show/master in the editor. Add a master fade (a few seconds, ticked on the show clock, live in show mode like a controller, cancelled by touching the fader) and offer 'Fade master to black' / 'Fade master back' in those menus. Done looks like: a unit test of the ramp on a fake clock and a UI test that the menu item starts it.
