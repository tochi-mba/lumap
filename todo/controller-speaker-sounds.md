---
id: controller-speaker-sounds
title: Game sounds can come out of the controller's speaker
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/audio/player.rs, crates/lumap-session/src/state/game.rs]
depends: []
added: 2026-12-14
---
Brainstorm from the user (2026-12-14). A DualShock 4 or DualSense wired by USB appears to Windows as an ordinary audio output ('Wireless Controller'); over Bluetooth Windows exposes no audio device for it, so this is USB only and must say so. First find out whether ffplay (how lumap plays sound) can be pointed at a named output device on Windows; if not, this needs another route and should be re-scoped. Then: a setting 'Game sounds: room speakers / controller' that sends the arcade's short effects (paddle, brick, life lost) to that device while music stays on the room. Done: the device list is behind the AudioOut trait with a FakeOut test; a rig check task for the real pad.
