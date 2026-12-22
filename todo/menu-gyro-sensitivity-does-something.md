---
id: menu-gyro-sensitivity-does-something
title: *Gyro sensitivity* of the menu on the wall changes how fast it follows, or the slider goes
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/menu.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** *Gyro sensitivity* in `steps/ambient/menu.rs` (0.5 to 2 x) writes `gyro_sensitivity` of the spatial menu. Nothing reads it. The slider of the same kind for the pointer's sound is another value and does work.

**What a person meets.** They turn it from 0.5 to 2 and the pointer feels the same.

**Done looks like.** Decide first: wire it or remove it, and say which in the change. Removed means the control, its hover, its sentence in the guide and its entry in `docs/terms.json` go, and an old file that still holds the value opens with no error and no warning. Never leave it greyed with no reason. Wired: the menu's pointer moves that many times as far for the same turn. A test sets the slider by its label, feeds the same turn from a fake phone and pad, and sees the pointer go twice as far at 2 x.

**UI/UX.** The label and hover stay ("Pointer responsiveness when aiming across radial slices" could be plainer: "How far the pointer moves when you turn the phone or controller"). The phone does not change. The wall shows no number.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/rig/controllers.md`, the card phone-gyro-pointer-and-wall-inventory.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
