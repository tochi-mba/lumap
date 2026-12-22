---
id: proven-score
title: One number says how much of the map is proven, and it is tested to be true
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/scan/align/mod.rs, crates/lumap-app/src/editor/scan/align/sheet.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-session/src/scan/data.rs]
depends: [the-proof-pass, scan-bench]
added: 2026-12-15
---

The plan: "Proven": one score that can be trusted.

What: Show the share of outline length proven to be within the goal, and name the rest.
Why: "26 within, 3 off, 4 not measured" is for experts, and "aligned" can hide unseen sides. An
average error hides the one bad side.
How: for each sample, with measured miss `m`, error `s` and goal `T` (2 camera px, 1 where the
photo allows), the chance it is within is `Phi((T - m)/s) - Phi((-T - m)/s)`. Proven means 95 % or
more, **measured in photos taken after the last correction**, and no spill there. Unseen counts as
not proven. Score = proven length over total length. The words: "96 % proven within 3 mm. Not
sure: the right side of the tall panel (too dark)". Each side keeps one of: proven, close, unsure
(why), hidden. Keep it with the scan, and grey it out when `bumped-put-it-back` finds movement.
The number itself is tested: on the bench, of sides called proven at least 97 % must be right. If
not, widen every `s` by the factor that makes it true.
Files: new `crates/lumap-vision/src/align/score.rs`; `editor/scan/align/{mod,sheet}.rs`;
`editor/panels/scan/done.rs`; `crates/lumap-session/src/scan/data.rs` (`ScanInfo`, optional
fields).
Needs: `scan-bench`, `the-proof-pass`, `rim-light`. Gives the naming and reveal stages an honest
mark.
Risk and fallback: in a hard room the score is low though it looks fine. Say "could not prove",
never "wrong".
Done when: the 97 % rule holds on the held-back rooms and when sharpening or bounced light
doubles. On the wall: measure ten proven sides by hand; none over the stated distance.
Size: small. Value: 5. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the four files in the front matter exist;
`crates/lumap-vision/src/align/score.rs` is new. The sheet's UI tests are
`ui_tests/align_tests.rs`.

UI/UX (the task is mostly this, so be exact):
- Where: the align sheet and the scan's result, as the first line, in place of "26 within, 3
  off, 4 not measured".
- Words: "96 % proven within 3 mm." Then, only if there is a rest: "Not sure: the right side
  of the tall panel (too dark)." with one button that does the next thing ("Look closer" or
  "Check again"). When nothing could be proved: "Could not prove this map. It may still look
  fine." Never "wrong", never "failed".
- Millimetres only when the wall's scale is known; otherwise "within 2 camera pixels" is the
  expert's line and the plain line says "within a hair".
- Each side keeps one word: proven, close, unsure (why), hidden. On the wall picture each is
  drawn with a different line style as well as a colour (solid, dashed, dotted, none), so it
  reads without colour.
- For an expert: the old three counts and the per-side figures under "Details".
- Greyed out, with "The projector may have moved since" when `bumped-put-it-back` finds
  movement; the button is then "Check again".
- Every line has an accessible name that starts with its state ("Proven: left side of door").
- Never shown during a live show.
- Guide: `docs/rig/alignment.md`; `docs/terms.json` gets "proven"; CHANGELOG line.

Done looks like, by the real way in: the 97 % rule on the held-back bench rooms (the task), a
UI test in `align_tests.rs` that runs the check on a fake scan and reads the sentence and the
named unsure side, and a test that an older scan file without the new optional `ScanInfo`
fields still opens.

Size: one change (small), after its depends.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-proven-score.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
