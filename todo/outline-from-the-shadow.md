---
id: outline-from-the-shadow
title: A thing's outline is read from the shadow it throws in the projector's light
status: open
priority: 2
area: scan
files: [.claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/unreached.rs, crates/lumap-session/src/scan/surface/mod.rs]
depends: [one-line-for-each-side]
added: 2026-12-15
---

The plan: Read the outline from the shadow.

What: The shadow an object throws on the wall is bounded by the last rays that just pass the
object. Carried through the wall's own map, the far border of the shadow *is* the object's outline
in projector pixels.
Why: At black, shiny or round things the object has no readings to carry its side with. The wall
behind is usually easy to read. `fitting.md` describes the bowl whose lip had to be found by hand
from where readings stop and start. This also answers a question the photo cannot: on a round
object the camera and the projector see *different* outlines, and only the projector's matters.
How:
1. `D` = the direct light (stripe minus inverse, from `one-clean-photo-in-true-light`, in true
   light) divided by its value on the lit wall nearby. The shadow is where D falls under a tenth.
   White minus black is not enough: stage six found a shadow that bounced light had lifted by 31
   levels, over three times the limit in `unreached.rs`. Without stripe photos use W - B and
   measure D from the shadow's own level up to the wall's.
2. For each step from `every-edge-says-what-it-is`, walk away from the object along the jump
   direction, across the shadow, to where light returns. Fit that border with the same line or
   curve fit, at D = 0.5.
3. Carry it with the **wall's** H to projector px. No reading on the object is used.
4. Which sides: only those where the shadow lies on the camera's side of the object. With the
   camera left of the projector that is the left side. The others keep
   `sides-carried-by-their-owner`.
5. Where both exist and the object is flat, they must agree. The difference tests both the map and
   the edge. For round things use the shadow.
6. The border is slightly soft, because the projector's lens is not a point. The middle of the
   ramp in true light is still the right place.
Files: new `crates/lumap-vision/src/side/shadow_edge.rs`; `crates/lumap-vision/src/unreached.rs`
(relative limit, linear light); `crates/lumap-session/src/scan/surface/mod.rs`.
Needs: `one-clean-photo-in-true-light`, `every-edge-says-what-it-is`,
`one-clean-photo-in-true-light`, the wall's flat map. Gives masks and round things a side in
projector px.
Risk and fallback: the shadow falls on another object or a corner of the room: require that the
pixels just beyond the border belong to one flat face with at least 30 readings; otherwise do not
use it.
Done when: a synthetic black box and a ball in front of a wall have their shadow-side outline
within 1.5 projector px of the truth with no reading on either. On the wall: a dark or shiny
object is outlined with no light landing behind it on that side.
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

As the code stands. `crates/lumap-vision/src/unreached.rs` holds the fixed limit the plan
replaces; `crates/lumap-session/src/scan/surface/mod.rs` is where a surface's sides are set;
`crates/lumap-vision/src/shadow.rs` reads shadows for the live effects and is a different
thing; there is no `crates/lumap-vision/src/side/`. The direct-light picture exists already
(`direct.png`, `crates/lumap-session/src/scan/light.rs`).

UI/UX. No new control.
- What a person notices: a dark, shiny or round thing (a black speaker, a bowl) gets an
  outline that fits on the side its shadow falls, with no light landing on the wall behind
  it there.
- Where the shadow could not be used (it falls on another thing or into a corner), nothing
  is said and the side is found the old way; where the two ways disagree on a flat thing,
  the surface is marked "Not sure of this side" in words.
- The expert's hover on a side says how it was found: "From its shadow".
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- Words to update: `docs/rig/scan.md`, `docs/plans/one-scan.md`,
  `.claude/skills/lumap-show/references/fitting.md` (the bowl's lip no longer by hand),
  `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-outline-from-the-shadow.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
