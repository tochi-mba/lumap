---
id: library-reset-a-look-where-you-see-it
title: *Reset this look* is on the phone too
status: open
priority: 3
area: library
files: [crates/lumap-control/src/web/, crates/lumap-control/assets/remote-wall.js, crates/lumap-app/src/editor/panels/source_settings.rs]
depends: []
added: 2026-12-22
---
The tile's menu in the Library has the entry (written 2026-12-22, not built or run: docs/plans/untested/library-reset-a-look-where-you-see-it.md). What is left is the phone.

**What is true today.** *Reset this look* is in the look's settings and in its tile's menu, both through `reset_look` in `source_settings.rs`. The phone's page does not have it. A search of the page's scripts found no slider for a look's speed or tint either, so there may be no "where it shows a look's settings" yet: check that first, and if so put the button with what is on the wall.

**What a person meets.** Somebody on the sofa sees a look that is a mess, and the way back is on the computer.

**Done looks like.** The phone has the button, doing the same as the one in the settings, as one undo step, and refused in a live show as that one is. The edit itself then belongs in `lumap-session`, with the app's `reset_look` calling it, so that there is one. A test in `tests/remote/` presses the button and a Rust test follows the request to the changed look.

**UI/UX.** The same words: *Reset this look*, said after with "Undo brings your settings back." Held with a reason when nothing was changed. A plain button away from the sliders, so it is not hit by accident; guests do not get it.

**Also left: softly.** The wall should change softly, with no flash. Today the reset changes the picture at once, on every way in, as any other edit of a look does.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a68300c18cf5ae462): Written 2026-12-22, not built or run: see docs/plans/untested/library-reset-a-look-where-you-see-it.md
