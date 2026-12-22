---
id: menu-the-hidden-widget-buttons-setting-goes
title: The setting for a widget's menu buttons that nobody can reach is gone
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

**Done looks like.** Remove now. No to-do asks for it back, so nothing replaces it. `edit_widget_control_prefs` and the stored preferences go; every widget's menu keeps the buttons it has today. A test compares each kind's buttons before and after, on the wall's menu and in the phone's list, and an accessibility-tree test finds no control for choosing them (there is none today). A file that still holds the old value opens with no error and no warning, and the value is ignored.

**UI/UX.** Nothing a person sees changes: there never was a control for it. No guide page names it.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: a control that does nothing is a lie on screen, so it goes now.

## Docs & ADRs to update

- The card phone-gyro-pointer-and-wall-inventory.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
