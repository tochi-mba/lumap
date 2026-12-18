---
id: tangible-object-spots
title: Marked spots on a desk or shelf react when real objects are placed, lifted or moved
status: later
priority: 3
area: vision
files: [crates/lumap-session/src/vision.rs, crates/lumap-sources/src/widget/mod.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: [object-tree]
added: 2026-12-17
---

Because `what-the-camera-should-see` cleanly subtracts what the projector itself drew (and `object-tree` knows flat horizontal shelves, tables, and counters), lumap can notice when a physical object is placed onto, lifted from, or slid across a small camera-watched spot - using lightweight foreground diffing rather than cloud ML.

Parked (`status: later`) until a high-value interaction pattern is picked (physical mode tokens, pickup/drop triggers, or tabletop board-game tracking).

The plan: Pure tangible-spot occupancy detector driving room mode triggers and reactive wall/tabletop feedback.

**What:** New pure module `crates/lumap-vision/src/tangible_spots.rs` watching small user-marked physical zones on shelves, desks, or nightstands using the expected-difference camera mask.

**Potential high-value uses:**
- **Physical room-mode tokens on a desk/nightstand:** Place a chosen object on a "Work", "Movie", or "Sleep" spot to shift the whole room without touching a phone or voice assistant.
- **Pickup / put-down triggers:** Lift your game controller off a tray -> living room switches to Game Mode; drop keys on the hallway dish -> welcome evening atmosphere wakes; remove laptop from desk spot -> desk screens wind down.
- **Tabletop board games & miniatures:** Watch grid/zone occupancy on a table so projected fog-of-war, status rings, or sound effects follow physical pieces and cards as players move them.

**How:**
1. Let users define small anchor regions on mapped horizontal surfaces with an empty-spot baseline.
2. Evaluate foreground deviation inside each spot from `vision/expect.rs` (compensating for projector animations falling on the table), filtering passing hands via settle/lift dwell timers (e.g. 800 ms steady change -> placed; 600 ms back to baseline -> lifted).
3. Emit spot events (`spot:<id>:placed` / `lifted`) into session rules and optional projected ring/indicator widgets around the spot.

**Files:** new pure `crates/lumap-vision/src/tangible_spots.rs`, `lumap-session/src/vision.rs`, `lumap-sources/src/widget/mod.rs`, `lumap-app/src/editor/panels/steps/ambient.rs`.

**Needs:** `what-the-camera-should-see`, `object-tree`.

**Done when:** Synthetic camera tests prove reliable occupied vs empty transitions even while projected light animates across the table, ignore a 200 ms passing hand swipe, and fire rule triggers cleanly.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tangible-object-spots.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
