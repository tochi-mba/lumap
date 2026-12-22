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

**Needs:** `what-the-camera-should-see` (done), `object-tree`.

**Done when:** Synthetic camera tests prove reliable occupied vs empty transitions even while projected light animates across the table, ignore a 200 ms passing hand swipe, and fire rule triggers cleanly.

Where it lives (checked 2026-12-22): crates/lumap-vision/src/expect.rs is the "what the camera
should see" maths (`what-the-camera-should-see` is no longer on the list); the camera worker is
crates/lumap-session/src/vision.rs; rules are in crates/lumap-core/src/rules/ (camera zones are
`RuleTrigger::CameraZone`); zones are drawn in crates/lumap-app/src/editor/panels/steps/watch.rs.
`tangible_spots.rs` is new.

UI/UX (for when it is taken off *later*): a spot is a kind of zone, so it is made where zones are
made, not in a new place. Words: **Add a spot for a thing**; then "Take the thing away and press
Empty", "Put it down and press There". Each spot has a name the person types ("Keys dish"). The
row reads as a sentence, as rules do: "When something is put on Keys dish, then Welcome evening".
While teaching, the card shows live "Empty" / "Something is there" so the person can prove it
before trusting it. Mistakes and failures: the camera was moved ("This spot may have moved. Mark
it again"), the room light changed a lot ("Too dark to see the dish"), a spot that flickers
("Keeps changing: make the spot smaller or hold longer"). A spot never fires a weighty action
(blackout, GO, recording) without the same hold as other triggers. In a live show the list is
locked and still shows what fired. Nothing is recorded and nothing leaves the computer; say so on
the card. Accessible names on every row; the live state in words, not colour. Guide:
docs/interactive/zones-and-gestures.md (not only docs/design/widgets.md); CHANGELOG under Added.

Done looks like, added: a UI test makes a spot by buttons alone, feeds drawn camera pictures with
and without the thing, and reads "Something is there" and the rule firing once.

Size: the detector and the rule trigger are one change; the ring drawn round the spot on the
table and the three "uses" are later changes, each its own to-do when picked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tangible-object-spots.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
