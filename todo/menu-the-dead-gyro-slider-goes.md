---
id: menu-the-dead-gyro-slider-goes
title: The *Gyro sensitivity* slider of the menu on the wall, which changes nothing, is gone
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

**Done looks like.** Remove now. No to-do asks for it back, so nothing replaces it. The slider and `gyro_sensitivity` of the spatial menu go. The sensitivity of the pointer's sound is another value, works, and stays. A kittest opens *Wall controls & menus* and finds no *Gyro sensitivity* in the accessibility tree, and *Gyro menu anchor* still there. A file that still holds the old value opens with no error and no warning, and the value is ignored.

**UI/UX.** The slider is gone and nothing else moves. No guide page names it, so none changes; its line in `docs/ordinary-names.txt` goes, unless another control still has that name. The phone and the wall do not change.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: a control that does nothing is a lie on screen, so it goes now.

## Docs & ADRs to update

- `docs/ordinary-names.txt`; the card phone-gyro-pointer-and-wall-inventory.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, crew4-menu-the-dead-gyro-slider-goes): Written 2026-12-22, not built or run: see docs/plans/untested/menu-the-dead-gyro-slider-goes.md
