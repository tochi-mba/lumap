---
id: one-second-pass
title: One short second pass replaces six close-ups
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/doubt.rs, crates/lumap-vision/src/closeup/mod.rs, crates/lumap-session/src/scan/session.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/detail.rs]
depends: [one-sided-stripe-pair-gets-its-true-exposure]
added: 2026-12-15
---
The only door for extra photos: every other stage hands in wishes here (clipped places, coarse
ones, glow, steps, undecided planes) and none of them starts a pass of its own. The second part is
the planes' wishes.

The plan: One second pass, for everybody.

What: After the first decode, one short series in which every doubtful place of the picture gets
its own pattern, all at the same time.
Why: Today up to six boxes are photographed one after the other, up to four minutes [code]. Other
stages ask for extra photos too: dimmer stripes for clipped places, undecided planes, slanted
lines, light just inside each side. One pass of 16 to 20 photos, 40 to 50 s, can serve most of
them [guess].
How:
1. Split the projector picture into cells of 64 px. Each cell has wishes with a value: clipped,
   coarse, glow, step edge, undecided plane. Take the best one for each cell: expected fall in
   error times area.
2. Content per cell: brightness from the first pass (bright enough for 60 to 85 % of the camera's
   range, never clipped); stripe width = the finest this cell read, plus quarter shifts; direction
   = across the edge for step cells.
3. Where the rough place is known to 32 px, a local code that repeats every 128 px is enough: 4 to
   5 pairs an axis. Where nothing is known, the full even-width code
   (`stripes-all-the-right-width`): those cells need 10 pairs an axis, so do them only if they are
   over 2 % of the picture.
4. Neighbouring cells that need very different light get an 8 px dim border. Glow cells are lit in
   two halves like a chessboard, so that bright neighbours do not flood them.
5. Read as the first pass is read. The old reading stays unless the new error is smaller *and*
   both agree within 3 sigma, or the new one passes every test and the old one was marked.
6. A further round only if it would improve at least 2 % of the lit area. Two rounds at most.

Files: new `crates/lumap-vision/src/second_pass.rs` (wishes, plan, pattern per cell); `doubt.rs`
(`choose` gives wishes), `closeup/mod.rs` (kept for the by-hand close-up),
`crates/lumap-session/src/scan/session.rs`, `session_tick.rs`,
`crates/lumap-app/src/editor/scan/closer/`.
Needs: `read-the-greys` (done) to `direct-light-decides` (done). Gives all later stages one door for extra
photos.
Risk and fallback: cells light each other: if a cell's readings get worse in the shared pass, it
goes to today's close-up with the rest dark. Somebody in the way: the sum check fails and the pair
is repeated.
Done when: on the bench with a clipped box, a dark thing and a glossy one, one pass of at most 20
photos reads at least as much as today's six close-ups. On the wall: the scan ends with one short
flicker over the picture, not six boxes.
Size: large. Value: 5. Sure: 3.

The plan: Read again only what the fit cannot decide.

What: Inside the same scan, spend the last 20 to 60 seconds where a plane, join or curve is
undecided.
Why: `doubt.rs` looks for bad readings; this looks for *undecided questions*, which is not the
same: a thin shelf edge may read well and still have too few readings to place.
How: after step 12, list: faces over 1 camera px expected error, joins marked unknown, curve or
plane within a whisker, regions under 12 fine readings but over 0.1 % of the picture. Rank by area
times error saved. For each box run the existing close-up with stripes one step finer. Coarse
stripes are not needed again: the plane already predicts the projector pixel within a few px, so
show only the 3 finest pairs that *read* there (stage one finds that 2 px stripes never do and 4
px ones only in places, so mostly 8 and 16 px), each shifted by a quarter band twice. That is 12
to 18 photos for all boxes together, since separate boxes can be shown at once. Add, refit those
faces, stop when nothing improves by 0.2 px.
Files: `doubt.rs` (`Reason`), `closeup/mod.rs` (a short sequence),
`crates/lumap-session/src/scan/detail.rs`.
Needs: `planes-with-three-numbers`; the capture stage's photo timing.
Risk and fallback: glare stays glare: one try per box, then mark unsure.
Done when: on the bench the share of faces over 1 camera px halves with at most 18 extra photos.
Size: medium. Value: 4. Sure: 3.

---

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. `choose` and `Reason` are in `crates/lumap-vision/src/doubt.rs`, the
close-up in `crates/lumap-vision/src/closeup/mod.rs`, its run in
`crates/lumap-app/src/editor/scan/closer/` and `crates/lumap-session/src/scan/detail.rs`.
There is no `second_pass.rs`. `read-the-greys` and `direct-light-decides` are no longer on
the list (done or renamed: check what they left).

UI/UX.
- What a person notices: the scan ends with one short flicker over the whole picture, about
  40 to 50 seconds, in place of up to six boxes one after another for up to four minutes.
- The scan's progress line says what is happening in plain words ("Looking again at the
  parts lumap is not sure of") and how long is left; "Stop" keeps the scan as it was before
  the pass.
- Somebody walking through repeats a pair of photos; the line says "Something moved. Taking
  that photo again." once, not every time.
- The by-hand close-up stays where it is for a person who wants it.
- A second round happens by itself only when it would help (2 % of the lit area), two at
  most, and is said the same way.
- Safety: the pass is stripes over the whole wall, like the scan itself, so it is part of
  the scan a person started and never starts alone. Glow cells lit "like a chessboard" are
  still pictures, not a flashing board; keep any change between photos under three a second
  over a quarter of the picture, as the scan's patterns do.
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- Words to update: `docs/rig/scan.md`, `docs/rig/scan-details.md`, `docs/plans/one-scan.md`,
  `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. A UI test runs a scan with the fake camera and sees one second
pass and its sentence, and "Stop" during it leaves the first pass's result.

Split when taken (the to-do says large). Two plans share this file:
1. The wishes: every stage hands in cells it doubts; the plan of patterns per cell; pure,
   in `crates/lumap-vision/src/second_pass.rs`, tested on the bench.
2. The pass in the scan session and its reading, with the fallback to today's close-up.
3. "Read again only what the fit cannot decide": the planes' wishes, after
   `planes-with-three-numbers`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-one-second-pass.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C26: this is the one door for extra scan photos (at most 20); what-the-wall-gives-back, proof-light-with-a-code and dark-parts-you-can-see were told to ask through it.
