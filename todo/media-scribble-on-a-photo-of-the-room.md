---
id: media-scribble-on-a-photo-of-the-room
title: Project Media: Scribble on a photo of the room, and it appears on the real room when you save
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room_view.rs, crates/lumap-sources/src/live_input/os.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: []
added: 2026-12-15
---

Pitch: lumap opens a photo of your room in your own paint program, and whatever you draw on it
appears on the real room when you save.

The moment: You draw a moustache on the clock in the photo, press save, and the clock on the wall
has a moustache.

How it works: lumap copies the scan's camera photo and opens it in the program that opens
pictures. On each save it takes the old photo away from the new one, so only your ink is left, and
lays that over the room, where it lands on the very things you drew on. You can also send the
photo to your phone and scribble with its own pen. The second thing you notice: the lines wobble
gently, like hand-drawn film. No scan: it asks for one. No music or people needed. Kept: the ink
alone, with the show; the copy of the room photo is deleted when you finish. The photo goes to a
phone only if you press that button.

Settings: Wobble 0 to 100 % (30); Glow 0 to 100 % (30); Each save is a new layer, or one picture
(one picture).

Built from: `camera.png` in the scan folder, `SourceKind::RoomView` and `lay_over_room` in
`crates/lumap-session/src/room_view.rs`, `crates/lumap-sources/src/live_input/os.rs` to open the
program.

Hard part: Some programs change the size or squeeze the picture on save. Match the size, ignore
faint differences and lone specks, and thicken lines to 3 px.

Done when: a test scribbles on a photo, saves it as a JPEG, and gets back the ink with under 1 %
stray pixels; on the rig a circle drawn round the light switch sits round the light switch.

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-scribble-on-a-photo-of-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
