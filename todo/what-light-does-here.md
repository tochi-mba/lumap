---
id: what-light-does-here
title: Each surface knows what suits it: picture, colour, glow or dark
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/room_features/mod.rs, crates/lumap-session/src/scan/surface/mod.rs]
depends: [light-layers]
added: 2026-12-15
---

The plan: What light does here: picture, colour, glow or dark.

What: Give every object one plain verdict with a reason, made from measurements: "Good for
pictures", "Colour and movement only", "Glows", or "Keep dark".
Why: A perfect outline on a switched-off television or a window is still a bad surface. The user
notices that lumap does not shine on the screen, the mirror or the plant unless asked.
How: simple rules over the inner pixels of each object, first match wins; every limit is tuned on
the bench and shown in the reason.

| Verdict | Measured by | Helped by the namer |
| --- | --- | --- |
| Screen or lamp that is on | `own light` or black photo bright and changing | tv, laptop |
| See-through or open | few readings, or readings on planes well behind the border | window, door opening |
| Mirror or very glossy | readings that fit no plane, or a plane behind the wall; small burnt spots whose tint is the projector's white on a coloured thing | mirror |
| Glows (cloth, wax, shade) | high bounced share where neighbours at the same sharpness are low, and contrast that *rises* with stripe width | light |
| Too dark | gain under a tenth of the wall's after correcting for distance and slant | |
| Too fussy (plants, cables, bottles) | many small pieces with many normals inside one outline: pieces per area and share of border with depth steps | potted plant, book |
| Only bounced | layer 1: no direct light | |
| Colour only | flat and bright but out of focus, or a print: high tint or edge density inside | |
| Good for pictures | everything else that is flat, lit, matte and sharp | |

Keep-dark objects become ready cut-outs with a margin of the outline's own error, not surfaces,
and feed `RoomFeature::keep_dark` in place of the four squares.
Files: new `objects/light_use.rs`; `room_features.rs` (clutter from objects);
`scan/surface/mod.rs` (`Seen::warning` shares the words).
Needs: `light-layers`, `object-tree`. Better with `names-a-person-would-use` and 7. Gives the
assembly stage masks and the show maker its choices.
Risk and fallback: a dark matte picture frame called "too dark" is still listed, just not offered
first. One click overrides, and the choice is kept through a rescan.
Done when: bench rooms with a mirror, a black screen, a lampshade and a plant get the right
verdict in 90 % and no matte white wall ever gets "glossy". On the wall: the screen and clutter
stay dark.
Size: medium. Value: 4. Sure: 3 (glow and gloss from a home camera are the weak part).

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-what-light-does-here.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
