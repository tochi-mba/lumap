---
id: sony-hid-rig-check-and-saved-clip-osc
title: Check direct Sony HID pads on real controllers
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/live_input/gamepad/sony.rs, crates/lumap-sources/src/live_input/gamepad/helper.rs]
depends: []
added: 2026-12-14
---

With real Sony pads (one DualSense and one DualShock 4, each on USB and on Bluetooth) and no
DS4Windows running, check that:

- each pad gets its own card in the Game Mode card, with sticks, buttons and battery;
- *Identify* rumbles that pad alone;
- the room lamp's colour shows on the pad in the Room lamp role, and on no other;
- a Bluetooth pad switches to its full reports after the calibration feature read;
- tilting the pad steers the right way when "Tilt the controller to steer" is on;
- a pad that DS4Windows also exposes is listed once, not twice.

The code is crates/lumap-sources/src/live_input/gamepad/sony.rs (HidPads) and
helper.rs beside it. The helper's embedded C# was compiled with Add-Type under Windows
PowerShell 5.1 on 2026-12-14; nothing here has been tried on a pad yet.

Note (2026-12-15, controllers): Do it together with several-controllers-rig-check: the same evening, the same controllers. lumap keeps up to 16 PlayStation controllers now and joins one that is on USB and Bluetooth at once.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
