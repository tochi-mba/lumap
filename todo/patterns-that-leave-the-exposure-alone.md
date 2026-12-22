---
id: patterns-that-leave-the-exposure-alone
title: Patterns that never make the camera change its exposure
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/checks.rs]
depends: []
added: 2026-12-15
---

The plan: Patterns that leave the exposure alone.

What: Change the coarsest pair so that it lights half the rows like all the others, and let the
exposure settle before white is photographed.
Why: That one pair swung the exposure by a factor of two in both scans, and it is the only one the
decoder does not balance. Preventing the swing is safer than correcting it.
How: With n rows and a code of 2K values (n = 1080, K = 1024), the lower bits alone give r = v for
v < K, else 2K-1-v. Show T(v) = top bit XOR (r < m) and recover the top bit as T XOR (r < m). With
m = 480 the lit rows are 480 + 56 = 536 of 1080: 49.6 %. Having m at a multiple of 32 keeps the
mask readable when fine stripes are lost. In general m = n/2 - (n-K), rounded to 32, and nothing
changes when 40 to 60 % is lit already. It also helps 720 and 800-row projectors, whose top pair
lights 29 and 36 %. Order: after the black lead-in show a half-lit pattern until the anchor stays
within 2 % for 1 s, then start, and take black and white next to each other. Also take **white and
black as one pair of half-lit photos**: the squares of the camera check (the patchwork of
`camera-proves-it-sees-the-wall`) and their opposite. Per pixel the brighter of the two is white
and the darker is black, both at nearly the same exposure, because the total light hardly changes.
Bounced light is about equal in both, so it mostly drops out of the difference. Leave out a band
of 3 camera pixels along the squares' edges and fill it from a second arrangement or from plain
white. This is reasoned, not measured: compare it with plain white and black on the rig first.
Files: `crates/lumap-vision/src/graycode.rs` (`render_into`, `Decoder::finish`, `decode_axis`),
`crates/lumap-session/src/scan/session_tick.rs`, `checks.rs`, `closeup/` if it shares the code.
Needs: nothing. The top bit must be decoded after the lower ones.
Risk and fallback: a pixel whose lower bits are unread near row m cannot undo the mask; mark it
unread, as today. Half the projector's rows are not exactly half the camera's view, so
`one-exposure-for-all-photos` is still needed.
Done when: a round-trip test for 720, 768, 800, 1080, 1200 and 2160 rows decodes every row, and
the coarsest pattern lights 45 to 55 %. (The second one stays at 64 to 67 % on 720, 768 and 800
rows; the same trick can be applied to it later.) On the wall: the gains of the stripe photos of
one scan stay inside a factor of 1.5 (today 2.2; the target is my estimate).
Size: small. Value: 4. Sure: 5.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

As the code stands. `render_into` and `decode_axis` are in
`crates/lumap-vision/src/graycode.rs` (913 lines on 2026-12-20: new code in a new file); the
order of photos is in `crates/lumap-session/src/scan/session_tick.rs` and `checks.rs`.
`camera-proves-it-sees-the-wall` and `one-exposure-for-all-photos` are no longer on the list;
the patchwork of squares the plan borrows is in `crates/lumap-vision/src/sighting/`.

UI/UX. No new control.
- What a person notices: scans come out the same in a bright and a dim room, and the first
  seconds of a scan show a half-lit pattern for about a second before the stripes start. The
  scan's progress line says "Letting the camera settle" for that second, so it does not look
  stuck.
- If the camera never settles (within a few seconds), the scan goes on and its details say
  so in plain words: "The camera kept changing its brightness. Edges may be less exact."
- Old scans read as before: the decoder must still read a scan taken with the old patterns,
  by the version kept in the scan file.
- Safety: the settle pattern and the half-lit pair are still pictures; no more than three
  changes a second over a quarter of the picture, as the scan's other patterns.
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- Words to update: `docs/rig/scan.md`, `docs/rig/scan-daylight.md`, `docs/plans/one-scan.md`,
  `CHANGELOG.md`.

Done looks like: the round-trip test for 720, 768, 800, 1080, 1200 and 2160 rows; a test
that a scan saved before this change still decodes; and the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. The white-and-black-as-
one-pair idea is "reasoned, not measured": compare it on the rig first, as a card.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-daylight.md` -- bright-room / direct-light scan behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-patterns-that-leave-the-exposure-alone.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
