---
id: roomfx-reduced-motion-calms-the-wall
title: A person who asks for less motion gets calmer room effects on the wall
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `settings.reduce_motion` only feeds the editor's own theme (`editor/frame.rs`). The setting says so: "For lumap's own windows. The picture on the wall stays as it is." The *Reduced motion* under the spatial menu (`steps/ambient/menu.rs`) is for that menu only. No room effect reads either.

**What a person meets.** Somebody who gets dizzy from movement ticks *Reduce motion*, and the water, sparks and drifting light on the wall go on as before.

**Done looks like.** One choice for the wall reaches every room effect through its inputs (`Inputs` in `room.rs`). With it on, effects drift slowly, nothing shakes, spins or rushes, and an effect that cannot be calm shows a still of itself. A test drives the real tick box and compares how much two frames a second apart differ, for every effect in the list.

**UI/UX.** A tick box of its own next to the present one, off by default: *Calmer effects on the wall*, with the hover "Room effects move slowly and nothing rushes or shakes." It is kept with the room, not only this computer's windows. The phone's room controls show the same switch, with the same name. The present sentence under *Reduce motion* then points at it. It does not replace the flash limit.

**Owner decision.** D7 stands beside it: the three-flashes limit holds with this on or off.

**Split when taken.** 1. The switch and its way into `Inputs`. 2. The effects, a few at a time.

## Docs & ADRs to update

- `docs/design/room-effects.md`, `docs/ambient/atmospheres.md`, `docs/terms.json`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
