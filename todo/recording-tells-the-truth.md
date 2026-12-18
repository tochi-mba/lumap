---
id: recording-tells-the-truth
title: A recording says when its picture is stuck, and 'record every show' keeps trying
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/writer.rs, crates/lumap-app/src/editor/record/app.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-sources/src/recorder/mod.rs]
added: 2026-12-15
---

What is wrong: **A film of a frozen picture is reported as a good one.** Seen in the code.
- *You meet:* an hour of one still picture, and "Recorded".
- *Evidence:* `recorder/writer.rs:322-328` returns early when nothing new came and counts nothing;
  a repeated picture is taken as new. Only black or a lost camera sets `dark`. The go-live line
  "The camera is ready to record the show" tests only "not black" (`record/app.rs:45-48`,
  `state/readiness.rs:299`). The pill can only say time (`recorder/mod.rs:152-160`).

What is wrong: **"Record every show" tries once.** Seen in the code: `record/app.rs:27-35` asks
only at the moment the show goes live. If cameras are still being listed, it writes one status
line and gives up for the night.

The plan: A recording that tells the truth.

**What:** the recorder says while it happens that the picture is stuck, late or not of the wall,
and keeps trying.
**Why you would notice:** "REC 12:04, picture stuck" in time to fix it, not afterwards.
**How:** `Writer::look` counts time without a *different* picture
(`cameras-come-back-by-themselves`'s answer). The pill gets a second part and turns to the warning
tone. The result says "Good, except 40 s stuck at 12:04", with a mark at that place on the shelf.
"Record every show" stays *wanted* and starts as soon as a camera is there, saying how much it
missed. The crop uses only scans made by this camera.
**Files:** `writer.rs:311-337`, `recorder/mod.rs`, `record/app.rs:27-59`, `290-313`,
`readiness.rs`.
**Needs:** `cameras-come-back-by-themselves`, and `playlist-ticked-shows-back-to-back`, which makes
a start that cannot happen yet stay wanted: use the same rule here for a camera that is not there.
**Risk and fallback:** none worth naming; it only adds words.
**Done when:** a fake camera that freezes for 5 s gives a result that says so; a camera that
appears 20 s into a show is filmed from then on.
**Size:** small. **Value** 4. **Sure** 5.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-recording-tells-the-truth.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
