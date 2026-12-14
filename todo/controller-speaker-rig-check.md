---
id: controller-speaker-rig-check
title: Rig check: game sounds on the real controller's speaker over USB
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/game_sfx.rs, crates/lumap-sources/src/audio/player.rs, crates/lumap-sources/src/live_input/os.rs]
depends: []
added: 2026-12-14
---
On the real rig, plug the pad in by USB, choose Game sounds: Controller (USB only) in the Game Mode card, play Room Breaker and Light Chase, and check: the note names the pad's speaker; the effects come out of the pad, not the room; latency is short enough to feel tied to the hit (ffplay starts a process per effect); over Bluetooth the note says none was found and the room plays them. If the Windows endpoint name of this pad is not matched by controller_speaker (it looks for 'Wireless Controller' or 'DualSense'), add its name and a test. Done: a note of what was heard on the task, and any fix.
