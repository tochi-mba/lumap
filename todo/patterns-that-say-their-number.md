---
id: patterns-that-say-their-number
title: Every frame says which pattern it shows
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/sync.rs, crates/lumap-session/src/scan/extra_cams.rs]
depends: []
added: 2026-12-15
---

The plan: Patterns that say their number.

What: Tint the light of each pattern in a repeating cycle of three, so that the average colour of
the lit area says which pattern a frame shows.
Why: 17 to 58 % of the photos were taken on the clock because fine stripes look alike from afar,
and extra cameras are always on the clock. A late frame there is a silent error. It also ends
waiting longer than needed.
How: The bright stripes go white, white with 25 % less blue, white with 25 % less red, and round
again, with inverses in the same cycle. Per frame, average B/G and R/G over the lit pixels,
divided by the same ratios in the white photo, and take the nearest of the three states. Accept
the frame when it shows the new state in two distinct frames running. The state before it means
"still the old one", the third means a pattern was missed. Decode on green alone, so the tint does
not enter the stripes. Averaging over thousands of pixels survives compression, which mostly blurs
colour finely, not broadly. The three states are re-learnt from the first three patterns, so a
moving white balance does not matter much.
Files: `graycode.rs` (a tint beside each `PatternFrame`), `session_tick.rs` (`gray_frame`), new
`crates/lumap-session/src/scan/tag.rs`, `sync.rs`, `extra_cams.rs`.
Needs: nothing. Works with `one-exposure-for-all-photos` (not on the list: done or renamed).
Risk and fallback: strong colours on the wall or little light weaken it. If the three states are
not at least 4 times their own scatter apart after three patterns, go back to `Detail` and the
clock for this camera, and log it. Patterns must be held, not blended, or an unmixing patent comes
near.
Done when: with a fake camera whose lag jumps between 0.3 and 3 s and which drops frames, no photo
is of the wrong pattern in 50 runs, and none is on the clock. On the wall: the log line says "0 on
the clock" over the Wi-Fi phone.
Size: medium. Value: 4. Sure: 3 (the colour margin is my estimate; it has not been tried on a real
stream).

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the patterns are `PatternFrame` in
`crates/lumap-vision/src/graycode.rs` (line 19: `White`, `Black`, `Bit`); the picture sent to
the projector is made by `gray_frame` in `crates/lumap-session/src/scan/session_tick.rs` (676).
The rule "wait to see it, not go by the clock" is described in `scan/detail.rs` (37) and
`scan/checks.rs` (358). `scan/tag.rs` does not exist yet: it is new.

Done looks like, by the real way in: a session test beside `scan/session_tests.rs` runs a whole
scan through the fake camera with lag jumping between 0.3 and 3 s and dropped frames, 50 seeds,
and asserts that every kept photo carries the tag of its pattern and none was taken by the
clock; a second test gives the camera a strongly coloured wall and sees the fall back to
`Detail` and the clock, with the log line. `extra_cams_tests.rs` gets the same for a second
camera.

UI/UX: the person presses nothing new. What they see: the stripes on the wall are faintly
tinted (white, a little yellow, a little cyan) and the scan ends sooner. The scan sheet keeps
its words; when a camera falls back to the clock the sheet's line for that camera says in plain
words "<camera name> could not read the colour marks, so lumap waited a little longer for each
photo", and the expert's figure ("0 on the clock") goes in the log and in the scan's details
(`docs/rig/scan-details.md`). Nothing is asked of the person and nothing can be got wrong.
Safety: the tint is a held, steady picture; the number and pace of patterns does not rise, so
no new flashing. A scan never runs during a live show, so the show is not touched.

Size: one change, as the task says (medium).

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-patterns-that-say-their-number.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
