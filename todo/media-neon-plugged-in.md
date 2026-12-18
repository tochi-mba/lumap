---
id: media-neon-plugged-in
title: Project Media: Neon, plugged in, your word wired along the real door frame to the real socket
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: Type a word and it hangs on the wall as a neon sign, wired along your real door frame to
your real socket.

The moment: Someone switches the room light off, and the sign buzzes and strikes, letter by
letter.

How it works: Single-line letters drawn as glass tubes. Click the socket or the light switch in
the wall photo, and a cable of light finds its way there along real edges, with pulses running up
it. The camera sees the room go dark and the sign strikes. The second thing you notice: one letter
is faulty. It sputters softly, and holding a hand over it fixes it for a while. No camera: it is
always lit, or on a button. No scan: a straight cable to the edge of the picture. Music: the
pulses keep the beat. Kept: the words, with the show.

Settings: Words, up to 20 letters; Colour (pink); Lights up: when the room goes dark, always (when
the room goes dark); Faulty letter (on).

Built from: `edge_dt` and `nearest_edge` in `crates/lumap-vision/src/room_fields/mod.rs`, the neon
brush in `crates/lumap-vision/src/paint/mod.rs`, a small single-stroke letter set (the Hershey
letters are free to use with credit; check the wording before shipping).

Hard part: The cable's route. Make clutter and bare wall costly and edges cheap, and let the
person drag three points. The sputter stays slow and on one letter, well under the flash limit.

Done when: a render shows the cable on real edges for most of its way and every tube 5 px or
wider; a test with the room going dark strikes the sign once.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-neon-plugged-in.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
