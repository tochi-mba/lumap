---
id: every-surface-knows-its-part
title: Every surface knows its part: stage, star, chorus, line, spark, reading place or keep dark
status: open
priority: 2
area: scan
files: [crates/lumap-core/src/autoshow/cast.rs, crates/lumap-core/src/autoshow/mod.rs, crates/lumap-session/src/state/surface_parts.rs, crates/lumap-session/src/state/music.rs]
depends: []
added: 2026-12-15
---
Shared groundwork. The show maker, the ambient designer, the one-button room show and the
library's suggestions all have to know what a surface is good for. This to-do owns the one list of
parts: **Stage**, **Star**, **Chorus**, **Line**, **Spark**, **Reading place**, **Keep dark**.

Written 2026-12-22, not built (docs/plans/untested/every-surface-knows-its-part.md):
- `crates/lumap-core/src/autoshow/cast.rs`: `SurfacePart`, `SurfaceCard`, `surface_cards(&Project)`
  (names, size, shape, place, hidden) and `cast_surfaces(&[SurfaceCard])`.
- `crates/lumap-session/src/state/surface_parts.rs`: `Editor::surface_cards` adds what the scan
  measured (flat, sharp, light given back, room for words, ledges, clutter), and
  `Editor::surface_parts` casts from that. Callers outside the show maker use these two.
- The made show skips Keep dark and holds the Star back until the first big part; the surface
  inspector says the part.

**Left: the show maker goes by the scan too.** It casts from the show file alone, so clutter only
the scan knows of still gets looks. Give `make`, `build_keeping`, `build_party` and `rebuild_song`
in `autoshow/` a `parts: &BTreeMap<String, SurfacePart>` after `soft`, use it in `canvases` in
place of its own cast, and pass `&self.surface_parts()` where `soft` is passed today:
`finish_show` in `state/music.rs`, `state/rebuild_song.rs` and `state/new_show/party.rs` (two
calls). `state/music.rs` was held by the second crew on 2026-12-22: ask first. The inspector's
line then has to say the same, without measuring on every frame.

**Done when.** A session test puts a scan with clutter over a box, calls `make_show`, and finds no
made layer on the box.

The rest is split off: `light-walks-across-the-room` (the chase, the rise, the door's crack) and
`choose-a-surfaces-part` (chips on the map, a click changes the part; kept in the show file).
`what-light-does-here` measures more reasons to keep a surface dark; they belong on the card.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
  - `docs/perform/show-maker.md` -- automatic show planning, song structure, and transitions.
  - `docs/perform/music.md` -- soundtrack, tempo/metre strip, markers, and live music edits.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-every-surface-knows-its-part.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3 asked for a-show-with-a-story in depends; not added: a-show-with-a-story already depends on this to-do (through its chain), so it would be a cycle. This one comes first. It owns the seven parts (room-designs-itself now uses them).

Note (2026-12-22, crew4-every-surface-knows-its-part): Written 2026-12-22, not built or run: see docs/plans/untested/every-surface-knows-its-part.md

Note (2026-12-22, crew4-every-surface-knows-its-part): Reworked 2026-12-22 after the second reading, not built or run: see the last part of docs/plans/untested/every-surface-knows-its-part.md
