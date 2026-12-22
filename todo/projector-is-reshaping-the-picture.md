---
id: projector-is-reshaping-the-picture
title: lumap says when the projector itself bends the picture, and what to press
status: open
priority: 2
area: scan
files: [docs/rig/projectors.md]
depends: [depth-from-one-scan]
added: 2026-12-15
---

The plan: "Your projector is reshaping the picture".

What: When the solved projector is squashed or leans, say so once, with what it costs and what to
press.
Why: Reshaping resamples every picture: blurred 1 px stripes, soft text, less light, and part of
the chip dark
([ProjectorCentral](https://www.projectorcentral.com/Understanding-Lens-Offset-and-Lens-Shift.htm)).
lumap does this job itself, better, so switching it off is a free gain. It would also give stage
one finer stripes: they arrive at chip pixels [guess, not measured].
How: From `depth-from-one-scan`'s matrix: squash outside 0.97 to 1.03 or lean over 0.7 degrees,
each by over 4 errors, rung 1 only. Text by case: squash near 0.90 and little lean: "picture is
stretched to fill the chip: set aspect to *native* or *16:9*". Otherwise: "keystone or screen fit
is on: switch it off; lumap straightens by itself." Show the gain in picture size if it is known.
A second proof without solving: a fine one-pixel checker looks striped (moire) when resampled; one
extra photo from the close-up, or ask the person to look. Never demand it: everything works with
it on. After it is switched off, the old scan is void: say so first.
Files: `crates/lumap-vision/src/calib/upgrade.rs` (the split); a trouble reason in
`crates/lumap-session/src/scan/`; `docs/manual.md`.
Needs: `depth-from-one-scan`, `know-what-kind-of-room-it-is`. Gives: stage one a sharper
projector.
Risk and fallback: a wrong accusation. Hence rung 1 and 4 errors only, and "seems to".
Done when: synthetic squash of 0.95 and more is named, a plain projector never over 200 rooms. On
the wall: the message appears today; after switching it off the next scan finds squash 1.00 +/-
0.01.
Size: small. Value: 4. Sure: 3 (that it reshapes: 5; which setting does it: 2).

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-vision/src/calib/upgrade.rs` does not
exist (calib/ holds `directions.rs`, `lines.rs`, `mod.rs`): the split is new code or belongs to
`depth-from-one-scan`. Trouble reasons a person reads are in
`crates/lumap-vision/src/trouble.rs` and shown by
`crates/lumap-app/src/editor/trouble_marks.rs` and the scan result
(`panels/scan/done.rs`). The guide page for it is `docs/rig/projectors.md`.

UI/UX:
- Where: once, on the scan's result, as a "Worth a look" line, never a fault and never in the
  way: everything works with it on.
- Words (plain, and "seems to", as the task asks): "Your projector seems to be reshaping the
  picture itself (keystone or screen fit). lumap does that job better. Switch it off in the
  projector's own menu, then scan again: the picture gets sharper and a little bigger." For
  the stretched case: "Your projector seems to stretch the picture. Set its aspect to Native or
  16:9, then scan again."
- Two buttons: "How to switch it off" (opens `docs/rig/projectors.md` at that heading) and
  "Leave it". "Leave it" is remembered for this projector, so the line does not come back.
- Before the person changes anything, the line says the cost: "Your scan will need doing
  again afterwards."
- For an expert, under details: squash 0.93, lean 1.2 degrees.
- Accessible names on both buttons; the line is text, not a colour.
- Never shown during a live show.
- Guide: `docs/rig/projectors.md`, `docs/reference/troubleshooting.md`; CHANGELOG line.

Done looks like, by the real way in: the bench in the task (0.95 squash named, a plain
projector never over 200 rooms), plus a UI test that opens the result of a fake scan with a
squashed projector, finds the line and both buttons by name, presses "Leave it" and does not
see the line on the next scan.

Size: one change, after `depth-from-one-scan`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
  - `docs/manual.md` -- already named in task; update behavior and examples to match final code.
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
