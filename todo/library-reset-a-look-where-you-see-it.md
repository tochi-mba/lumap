---
id: library-reset-a-look-where-you-see-it
title: *Reset this look* is in the tile's menu and on the phone
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/source_settings.rs, crates/lumap-app/src/editor/panels/steps/library_menu.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** *Reset this look* is only in the source's settings (`source_settings.rs`). The tile menu (`library_menu.rs`) and the phone's page do not have it.

**What a person meets.** Somebody has turned every knob from the phone, the look is a mess, and the way back is on the computer, in another panel.

**Done looks like.** The tile's menu has the entry and the phone has the button where it shows a look's settings. Both do the same as the one in the settings, as one undo step. A kittest opens the menu and picks it; a test in `tests/remote/` presses the phone's button and a Rust test follows the request to the changed look.

**UI/UX.** The same words everywhere: *Reset this look*, said after with "Undo brings your settings back." It is held with a reason when nothing was changed. On the phone it is a plain button away from the sliders, so it is not hit by accident; guests do not get it. The wall changes softly, with no flash.

**Owner decision.** none of D1 to D14 binds it.

**Split when taken.** 1. The tile's menu. 2. The phone.

## Docs & ADRs to update

- `docs/design/looks.md`, `docs/interactive/phone-remote.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
