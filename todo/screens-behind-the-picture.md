---
id: screens-behind-the-picture
title: Trial on the wall: work on the desktop behind the projector's picture, with no driver
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/outputs_paint.rs, crates/lumap-sources/src/live_input/mod.rs, crates/lumap-session/src/displays.rs, docs/plans/screens-on-surfaces.md]
depends: [screens-measure-the-delay]
added: 2026-12-15
---

The owner's real wish is to work on the surfaces as on monitors. Windows needs a display for that,
and the projector already is one: its desktop lies under lumap's picture. This trial finds out
whether that desktop can be the screens. It needs the rig and a person. Build it behind a setting
that is off, and write down the verdict.

How it would work (each part is documented, the sum is a guess):
1. The projector window stays on top, full screen, lets clicks through (`MousePassthrough(true)`)
   and is left out of captures (`ContentProtected(true)`, Windows 10 version 2004 or newer).
2. lumap captures that display with gfxcapture. With its own window left out, the desktop behind
   should arrive.
3. Each chosen surface shows the part of that desktop that lies under it: its outline's box in
   projector pixels, cut with the surface's crop. One capture feeds all. Door and wall then lie
   beside each other as in the room, the pointer crosses the way it looks, and one captured pixel
   has one projector pixel.
4. Only surfaces switched to *Desk* show it; the rest of the show goes on as it was.

Find out, yes or no, each with one photo of made-up content:
- Does the desktop arrive, with no mirror in it? At how many pictures a second, and what does it do
  to the show's own rate?
- Does a page in Chrome keep moving under the picture?
- Does a menu, a tooltip or the taskbar come up over lumap's picture, unbent? Menus are topmost
  windows too, so this is the likeliest failure. If so: does asking for the top again help without
  flicker?
- Is a second, unbent pointer drawn on the wall, and how far off is it on a gently and on a strongly
  bent surface? Windows' MagShowSystemCursor can hide the system pointer (Magpie uses it). Try it
  only if the pointer comes back by itself when the helper is killed: one that stays hidden after a
  crash ends this road.
- Typing: the time from key to wall, from a phone film of both. Does a paragraph feel right?

Edges to hold even in the trial: the setting turns off from the keyboard alone; lumap closing or
crashing leaves an ordinary desktop with ordinary windows; blackout and Cover work; two projectors:
each is its own desk; the projector unplugged: Windows moves the windows and lumap says so.

Done when: the plan says "take it" or "leave it", with the figures. Take it: split the finishing (a
button **Use as a desk**, moving a window from surface to surface, the guide) into tasks. Leave it:
remove the code and go on to screens-extra-displays.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/screens-on-surfaces.md` -- already named in task; update behavior and examples to match final code.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-behind-the-picture.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
