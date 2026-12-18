---
id: media-the-cover-melts
title: Project Media: The cover melts off its frame and flows back as the next song's
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/room_fx/waterfall.rs, crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-sources/src/bands.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: The cover of the song that is playing melts off its frame, pours along the real shelf, and
at the next song flows back up as the new cover.

The moment: The song changes and the puddles run uphill.

How it works: Colour leaves the cover from its lower edge, faster in loud passages. Each drop
keeps the colour it left with, pools on real ledges, and drips off their ends. The second thing
you notice: the pool on the shelf is striped with the last three songs, like sand in a bottle. No
music: it melts a picture you choose and puts it back. No scan: it drips down the surface and
fades. No people needed; with *Live camera reaction* on, a hand parts the stream. Kept: nothing;
the cover comes from Windows' own media controls and stays in memory.

Settings: Melts over: the whole song, the last minute, loud passages (the whole song); Thickness 0
to 100 % (50); Songs left in the pool 0 to 3 (3); Picture: the song's cover, or one I choose (the
cover).

Built from: `crates/lumap-vision/src/room_fx/waterfall.rs`, `AlbumArt` in
`crates/lumap-sources/src/live_input/now_playing.rs`, `crates/lumap-sources/src/bands.rs`.

Hard part: The cover is shrunk to 96 px when it is read, which is mush on a wall: read it larger
for this. Mixed colours turn brown, so never mix them, lay them in stripes.

Done when: a test shows every colour in the pool was in the cover; a render shows the new cover
whole four seconds after a song change.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-the-cover-melts.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
