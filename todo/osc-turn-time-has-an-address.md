---
id: osc-turn-time-has-an-address
title: How long each picture stays up can be set on screen, by OSC and by MIDI
status: open
priority: 3
area: control
files: [crates/lumap-core/src/project/turns.rs, crates/lumap-core/src/project/params.rs, crates/lumap-app/src/editor/panels/steps/osc_addresses.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `Turns` in `project/turns.rs` has `seconds` (8 when nobody chose, 2 to 3600). `params.rs` and `osc_addresses.rs` have no address for it. No control for the seconds was found on screen either; the sheet for several files only says how long each stays.

**What a person meets.** Somebody drops ten photos on a surface and they change every 8 seconds. There is nowhere to make it 20, and a controller cannot do it either.

**Done looks like.** One parameter address for the seconds, read and set through `get_param` and `apply_patch`, so cues, undo, OSC and MIDI follow. A kittest changes it by its label, an OSC test sends the address, and both see the next change come at the new time. Values outside 2 to 3600 are held to the ends.

**UI/UX.** In the inspector of what takes turns: *Each one stays for*, a drag value in seconds labelled by that text. Changing it does not jump to the next picture. The phone shows it only if it already shows that source's settings. The wall shows no number.

**Owner decision.** D7: 2 seconds stays the shortest, far below any flashing.

**Split when taken.** 1. The address. 2. The control on screen.

## Docs & ADRs to update

- `docs/reference/osc.md`, `docs/design/media.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
