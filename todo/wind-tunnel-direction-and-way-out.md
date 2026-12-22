---
id: wind-tunnel-direction-and-way-out
title: Wind Tunnel: wind from any side, a new pattern button and a way out
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/wind_tunnel.rs, crates/lumap-core/src/project/room_tuning.rs]
depends: []
added: 2026-12-22
---
Left over from Wind Tunnel, the first of five-generative-room-effects (written 2026-12-22: crates/lumap-vision/src/room_fx/wind_tunnel.rs).

1. Wind direction as a setting. The wind always blows from the left. The solved wind is linear in its direction, so solve it once more for a wind from the top (find_things and blow_round_them in Air) and mix the two by the angle; streaks then start on whichever sides are upwind, and wakes trail downwind. The setting is a new optional field of RoomTuning (crates/lumap-core/src/project/room_tuning.rs) with a parameter address, so OSC, MIDI, cues and undo reach it. That is the show file's format: build and test it, do not write it first.
2. A "New pattern" button that changes the seed (a second new optional field): the seed is fixed at 31 in crates/lumap-session/src/room/light_fx.rs. The other four effects want the same one.
3. The way out. The effect fades in over 2 s, and light follows it slowly, but nothing tells an effect that it is being taken off, so taking the tile off or a cue with no fade cuts it to whatever is under it: to black that is only a fall, to a bright picture it is one sudden rise. roomfx-every-effect-gets-the-kit asks for a 2 s way out for every effect: do it there, once.
4. The frame time, which nobody has measured: 600 frames in a session test or the room_fx_sheets example, against 8 ms.

Done: the wind blows from any side with a test that the smoke parts round a box from the top too, the two settings are in the panel with UI tests, and the frame time is in the change.

## Docs & ADRs to update

- docs/design/room-effects.md (Living patterns), CHANGELOG.md, the lumap-show skill's project-format.md for the new fields.

Note (2026-12-22, the last reading of Wind Tunnel): how fast its light may rise, and what is not covered. Lead 2026-12-22: `RATE` stays 0.18 and `TINT_RATE` 0.15, safe before bright. To check on the rig: can the streaks be seen from the sofa? If they are too faint, the cure is a longer smoke trail (`TRAIL`), never a faster rate. The limit is kept inside the effect, so what comes after it can still break D7 (no more than three rises of a tenth of full light in a second). All worked out, none measured:
- One Wind Tunnel source shown on two surfaces that overlap is one thread and two layers of light, and takes no share: up to 4.6 rises a second over a bright picture.
- The projector's own contrast, brightness, gain, gamma and sharpness multiply the pace: over 3 a second from about 1.5 times, 4.0 at 2 (the top of the sliders for contrast and brightness), 7.9 at 4 (the most OSC may set).
- Four Wind Tunnels on one projector are 2.9 a second, but 4 rises fit in one second when a person walks in at the end of them; six are 3.8, and from eleven on 8-bit rounding leaves no limit at all.
The one limiter at the output (`made-things-stay-safe`) is the cure for all three.
