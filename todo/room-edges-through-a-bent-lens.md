---
id: room-edges-through-a-bent-lens
title: Straighten edges for a wide lens before a line is fitted to them
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/room_features/segments.rs, crates/lumap-vision/src/room_features/evidence.rs]
depends: []
added: 2026-12-15
---
A phone's lens bends a long shelf by up to 25 camera pixels in the corner of the picture, so the finder may break it into two edges or miss an end. The scan knows the lens (ScanInfo.lens) and the wall fit already uses it. Do: take the pixels of a segment through the lens before lines are fitted and merged. Done when a drawn room (testroom.rs) seen through a lens with k1 0.03 gives the same edges with the same end errors as without.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-vision/src/room_features/segments.rs`
(its header already notes that "a lens, a bottle or a lead" bends a line) and `evidence.rs`;
the lens is `ScanInfo.lens` (`pub lens: Option<LensInfo>` in
`crates/lumap-session/src/scan/data.rs` 145), with the lens maths in
`crates/lumap-vision/src/lens.rs` and `lens/`; the drawn room is
`crates/lumap-vision/src/testroom.rs`.

UI/UX: no new control and no new words. What a person sees: in "Light on the room's edges"
(the features list in Design), a long shelf near the corner of a phone's picture is offered as
one edge with both ends in the right place, where today it may be two edges or stop short.
With a scan that has no lens reading, nothing changes. The straightened pixels are used only
for fitting; the light is still drawn where the scan says the edge is.

Done looks like: the task's test (the drawn room through a lens with k1 0.03 gives the same
edges with the same end errors as without), one more that a scan with `lens: None` gives
exactly today's edges, and the saved-scan figures in `docs/plans/one-scan.md` ("Edges worth
lighting") run again and written down if they moved. CHANGELOG line under fixes.

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, crew4-room-edges-through-a-bent-lens): Written 2026-12-22, not built or run: see docs/plans/untested/room-edges-through-a-bent-lens.md
