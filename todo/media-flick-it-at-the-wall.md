---
id: media-flick-it-at-the-wall
title: Project Media: Flick it at the wall, swipe a photo off your phone and it lands on the shelf
status: open
priority: 2
area: library
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Build this early: the drawing, the voice and the photo line use the same safe way in from a phone.

Pitch: Swipe a photo up off your phone and it flies to the wall, bumps down onto the real shelf
and leans there.

The moment: The photo leaves the phone under your thumb and lands in the room.

How it works: The remote page takes or picks a photo and waits for a flick. Its speed and angle go
with it. On the wall the photo arrives large, shrinks as it flies away from you, hits, tumbles
over real ledges and comes to rest upright. The second thing you notice: on a crowded shelf it
pushes the others along, and the last one falls off the end. No scan: it lands at the bottom of
the surface. No music or other people needed. Kept: the photo, with the show, until its time is up
or you press *Keep*. The phone makes the photo smaller first, which also drops the place it was
taken.

Settings: Who may throw: me, or guests with my OK (me); Stays 1 minute to all night (30 minutes);
Size 10 to 50 % of the wall's height (20).

Built from: `crates/lumap-control/src/web/mod.rs` and `routes.rs` (a request is read as text and
cut at 64 KB today, so pictures need a route of their own), `roles.rs`,
`crates/lumap-vision/src/physics/`.

Hard part: Accepting files from a phone safely. Take JPEG only, at most 4 MB, decode it before
keeping it, give it a name of lumap's own, and show a guest's photo to the host first.

Done when: tests refuse a file that is not a picture, one that is too big and one from a link that
may not send; a real phone's photo lands upright.

Size: medium. Wow: 4. Build this early: ideas 6, 9, 11 and 17 use the same door.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-flick-it-at-the-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
