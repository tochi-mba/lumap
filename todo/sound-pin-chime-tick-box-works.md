---
id: sound-pin-chime-tick-box-works
title: The tick box for the memory-pin chime turns that chime on and off
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/piece_audio.rs, crates/lumap-session/src/state/room_audio.rs, crates/lumap-core/src/piece_audio.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** A pin's timer does ring: `collect_due_pin_clips` in `state/room_audio.rs` plays a bowl when it is due. But it builds its own settings and sets `memory_pin_countdown_chime` to true, so the tick box *Memory-pin countdown chime* (`steps/ambient/piece_audio.rs`) changes nothing. The other code that reads it, `step_memory_pin_countdown` in `piece_audio.rs`, is called by tests only.

**What a person meets.** They untick the chime and the pin still rings. (The older note that pins have no chime at all was wrong.)

**Done looks like.** Decide first: wire it or remove it, and say which in the change. Removed means the control, its hover, its sentence in the guide and its entry in `docs/terms.json` go, and an old file that still holds the value opens with no error and no warning. Never leave it greyed with no reason. Best answer: one switch where pins are set, since the box now sits on a clock's sound and a pin belongs to no clock. Then `step_memory_pin_countdown` goes. A test unticks it by its label, lets a pin come due through the real tick, and hears nothing from the fake sound; ticked, it hears one.

**UI/UX.** *Ring when a pin is due*, beside the pins, on at the start. The pin itself still shows on the wall that it is due, by a word and not by a flash. The phone's pin list has the same switch if it lets a person set a timer.

**Owner decision.** D3: M mutes it with everything else.

## Docs & ADRs to update

- `docs/ambient/sound.md`; the card bedside-dock-winddown-focus-and-pins says not to count on the chime: correct it.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
