---
id: widget-behind-this-wall
title: New widget: Behind this wall, the stars and planets that are really there now
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/paint/light.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The wall turns to night glass, and the stars, planets and moon you see are the ones really
there, in that direction, right now.

The moment: "That one is Jupiter." Walk outside, look the same way, and it is.

How it works: You say which way the wall faces, once. The brightest stars appear as points,
planets as steady warm dots, and the moon at its true phase, moving as slowly as they do. Once a
minute one of them is named in large letters for six seconds. Second thing: when the moon is up,
the side of every real frame and shelf that faces it has a thin cold glint, and when it sets it
goes down behind the real shelf. By day a warm glow stands where the sun is. No people or music
needed. No scan: the sky without the glints. It is a map of that direction and not a true window,
since things line up exactly from one seat only, and the inspector says so.

What a guest sees: A few quiet stars, then a name they can check.

Where the information comes from: All worked out on the computer from the clock, the place set for
the Ambient scene, and the wall's direction. The stars are a short list lumap ships (the three
hundred brightest, numbers only, from the Bright Star Catalogue as NASA publishes it); the planets
come from published orbit formulas. No internet.

Private: Your place and which way your wall faces are never shown.

Missing or stale: No place set, no sky: a guess from the time zone would be wrong, and a wrong sky
is worse than none. The inspector asks for it.

Settings: *This wall faces* (compass, or "the sun sets behind it"); *How much sky* 40 to 120
degrees, default 70; *Say the names*, default on; *Faintest star* magnitude 1 to 4, default 3.

Built from: `sun.rs` and `SunLocation`, `moon_phase` in `widget/kinds.rs`, `edge_dt` and
`edge_grad` in `room_fields/mod.rs` for the glints, the glow drawing in
`crates/lumap-vision/src/paint/light.rs`.

Hard part: A faint star is one dim pixel on a cheap projector. Show brightness by size (4 to 14
pixels), all at full light, and no more than about forty points at once. Confirm the star list's
licence before shipping it.

Done when: Tests place Sirius, Jupiter and the Moon for three known dates and places to within two
degrees; the owner finds the named planet outside.

Size: medium. Wow: 4

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-behind-this-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
