---
id: light-try-a-paint
title: Light: Try a Paint, see your wall in a new colour before you buy it
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/screen.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [what-the-wall-gives-back]
added: 2026-12-15
---

Kind: scenery you can use. Goes on: the main wall, with the whole projector behind it (needs a
scan).

Pitch: Your wall is deep green, the door frame and light switch are still white, and you have not
bought any paint.

The moment: It stops looking like green light and starts looking like a green wall.

How it works: The trick is what is left alone. Everything that is not the wall (doors, switch,
frames, furniture) gets plain white light at the same level; only the wall gets the paint's
colour, divided by what the wall already reflects. Because the trim is white, the eye reads the
rest as paint. Split the wall and compare two colours side by side, and switch the pretend light
between daylight and evening lamp to see the colour change as paint does. No scan: it tints a
surface and says that the trim cannot be kept.

Settings: `Paint` (a chart of 48 plain-named colours, or pick any); `Compare with` (nothing or a
second paint, default nothing); `Light in the room` (day 6000 K / evening 2700 K, default
evening); `Light level` (30 to 100 %, default 70).

Built from: the main flat wall in `crates/lumap-vision/src/screen.rs` (`Wall`);
`ScanData::off_wall` and `photo`; `RoomFields::clutter_keep`; surfaces that the user has already
mapped count as trim.

Hard part: A projector cannot make a wall paler than it is, and the line between paint and trim
must be clean. Grey out colours the wall cannot reach and say why; snap the mask to the scan's
edges (`SnapIndex`) and leave 3 px of dark between, as a painter's line.

Done when: on the synthetic room with a white box on a cream wall, the camera reads the chosen
colour on the wall within a small error and the box stays neutral; on the rig, someone asks what
colour it was before.

Size: medium (large without Fade the Room's reflectance work). Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-try-a-paint.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
