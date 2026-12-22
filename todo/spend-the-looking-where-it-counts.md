---
id: spend-the-looking-where-it-counts
title: Two or three cameras on one laptop, and the wall does not stutter
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/hands.rs, crates/lumap-session/src/vision.rs]
depends: []
added: 2026-12-15
---

The plan: Spend the looking where it counts.

**What:** With two or three cameras and one laptop, look hardest where it helps.
**Why the user would notice:** A second camera does not make the wall stutter.
**How:** a small planner, `session/eyes/plan.rs`, with a time allowance (a third of one core to
begin with; less when the wall drops pictures).
1. *Cheap, every picture, every camera:* the 160 x 90 comparison. It says where anything is.
2. *Follow:* reading the 21 points of a known hand, on its **best camera only**, 15 times a
   second, 5 for a still one.
3. *Find:* the palm finder only in a square round a difference that has no hand yet, cameras in
   turn, 4 a second in all. Never on an unchanged picture.
4. *People:* twice a second for the whole house, the camera with the most change first.
5. *Second view of the same hand:* only near a button of light, or when its place is unsure. Jobs
   are ordered by what they add, and each one's time is measured as it runs. A hand costs *times a
   second x time for one*, so six hands at 10 ms, 10 times a second, are 0.6 of a core: over the
   allowance, so all slow down alike and none is dropped. When it cannot keep up, the card says
   "Following 2 hands; more would slow the wall".
**Files:** `session/eyes/plan.rs`, `vision/hands.rs` (split find and follow), `session/vision.rs`.
**Needs:** the hand tracker that points at the right place and `one-camera-desk` (not on the list: done or renamed); **one measured
number first**: the time of both models in `tract` on the laptop.
**Risk and fallback:** The comparison misses a hand on dark content: one blind search every 2 s on
the best camera.
**Done when:** a test with made-up costs: two cameras with six hands stay under the allowance and
every hand is read at least 5 times a second; with nobody there, no model runs.
**Size:** medium. **Value** 4. **Sure** 4.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-vision/src/hands.rs`, `crates/lumap-session/src/vision.rs` exist; `crates/lumap-session/src/scan/eyes.rs` exists, but `session/eyes/plan.rs` is new (decide whether the planner belongs beside the vision worker instead). `one-camera-desk` is not on the list under that name: find what it became. The measured number the task asks for first is model-trial's.

## UI/UX

- No new control: lumap decides where to look. A person notices only that a second camera does not make the wall stutter.
- When it cannot keep up, it says so in plain words where the cameras are (Rig, the camera's card, and Interactive's hands section): "Following 2 hands; more would slow the wall." For an expert, the card's details show times a second per job and the share of a core in use.
- It never drops a hand silently: all slow down alike (in the task). A game that needs quick hands says "Hands are being read slowly (5 times a second): close other programs or use one camera."
- With nobody there, no model runs: the laptop's fan goes quiet. Say that in the guide; people do notice.
- The wall's frame rate comes first, always, also in a live show; nothing of this is drawn on a projector.
- Guide: `docs/interactive/hands.md`, `docs/rig/several-cameras.md`. CHANGELOG under Changed.

## Test that drives the real way in

The made-up-costs test in the task runs the planner inside the vision worker with two fake cameras (not the planner alone), and reads how often each hand reached the session; a UI test reads the "Following 2 hands" line.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-spend-the-looking-where-it-counts.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
