---
id: menu-widget-buttons-can-be-chosen
title: You choose which buttons a widget's menu on the wall has, or the hidden setting goes
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/spatial_menu.rs, crates/lumap-session/src/state/phone_pointer.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The menu on the wall reads each widget's preferences (`state/spatial_menu.rs`, `state/phone_pointer.rs`). `edit_widget_control_prefs`, the one way to change them, has no caller, so they are always the ones lumap starts with.

**What a person meets.** Every widget's menu has the same buttons, and nothing on screen offers to change them.

**Done looks like.** Decide first: wire it or remove it, and say which in the change. Removed means the control, its hover, its sentence in the guide and its entry in `docs/terms.json` go, and an old file that still holds the value opens with no error and no warning. Never leave it greyed with no reason. Removing is the smaller answer: the menu keeps today's buttons and the unused setting goes. Wired: the widget's inspector has the choice, and a kittest takes one button away and finds it gone from the menu on the wall and on the phone.

**UI/UX.** If wired: *Buttons in its menu*, tick boxes named by what they do, one undo step each, with at least one left on. The phone's list follows. The wall shows only the buttons that are ticked, at a size that can be read from the sofa. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/design/widgets.md`, the card phone-gyro-pointer-and-wall-inventory.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
