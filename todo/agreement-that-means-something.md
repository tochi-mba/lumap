---
id: agreement-that-means-something
title: Two looks that agree are proof, and lumap says so
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/merge.rs, crates/lumap-session/src/scan/placement.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-15
---

What is wrong: **The check that the cameras agree does not work.** *Proved in the code, then
measured.* `build_local_translation` (`merge.rs:177`) lays one view over the other by one sideways
shift. Views from different places never fit like that. I ran the same steps on two scans of one
wall that truly agree: one flat fit explains 99 % of their points to within 2.5 camera pixels. The
check called **89 % of the wall "unsure"**. The second check, inside one projector pixel, can
never fire: it asks for more than 2 pixels of spread where about 1.4 is the most possible
(`merge.rs:351-358`).

What is wrong: **"Agrees within 0.0 px" in Place by light is empty comfort.** *Proved and
measured.* `evaluate_second_camera_addition` (`merge.rs:456-513`) compares only readings already
matched to the same projector pixel, so they always agree. On those two scans the answer was 0.00,
and it would be just as small for two different rooms.

The plan: Agreement that means something.

**What:** replace both false checks with one true one: do all looks and the projector fit one
room?
**Why you would notice:** "These two looks fit together to 1.6 px" is true; "something moved
between them" stops a bad join; places lit by bounced light get marked.
**How:** for each projector pixel seen twice, measure the distance from the line the other view
allows (the eight-point fit in `stereo_fit.rs`), or, with a pose, from where the solved room says
it should be. Drop `build_local_translation` and the spread test. *Unsure* becomes "over three
times the usual noise". For the whole: when under 60 % agree, say "The projector or something
large moved since the first look". For a flat wall use the flat fit. `PlacementReport` says this
number, or nothing with fewer than 60 shared points.
**Files:** `lumap-vision/src/{merge,stereo_fit}.rs`, `lumap-session/src/scan/{placement,data}.rs`.
**Needs:** the branch.
**Risk and fallback:** an error along that line is invisible to two views; the projector as third
eye catches most of it.
**Done when:** two agreeing looks from 30 degrees apart mark under 5 % unsure (today 89 % on a
real pair); a projector nudged 1 degree between looks at a room with boxes is refused in 48 of 50;
a patch lit by a mirror is marked.
**Size:** small. **Value** 3. **Sure** 5.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `build_local_translation` (line 177),
`merge_projector_views` (216), `PlacementReport` (409) and
`evaluate_second_camera_addition` (451) are in `crates/lumap-vision/src/merge.rs`; the words
reach a person in *Place by light* (`crates/lumap-app/src/editor/panels/scan/
place_by_light.rs`) and on the scan's last page. "Needs: the branch" names no branch: take
it as nothing.

Done looks like, added: the three checks in "Done when" are tests on made rooms that anybody
can run; one more feeds two saved looks through the session's own placement path
(`scan/placement.rs`) and reads the sentence a person would see. A UI test in `ui_tests/`
sees that sentence, and sees nothing where there are fewer than 60 shared points.

UI/UX:
- Where: the line under the second camera in *Place by light*, and the scan's last page.
- Words: good: "These two looks fit together (1.6 px)." The number stays, in brackets, for
  the expert; the beginner reads the words. Bad: "The projector or something large moved
  since the first look. Scan again from the first place." with *Scan again*. Too little in
  common: say nothing about agreement, and say "The two looks share too little of the wall
  to compare."
- "Agrees within 0.0 px" goes away entirely.
- Unsure places are drawn hatched on the room picture with a legend, not in colour alone.
  "Lit by bounced light" is said as "light reaches here off a mirror or a shiny thing".
- A refused join changes nothing in the show and says so.
- Docs: `docs/rig/several-cameras.md`, `docs/rig/scan-details.md`; CHANGELOG under Fixed.

Size: small, one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-agreement-that-means-something.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
