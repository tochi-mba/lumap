---
id: it-looks-wrong
title: 'It looks wrong': pick what you see from six drawings and lumap finds the cause
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/scan/studio.rs, crates/lumap-session/src/state/readiness.rs]
depends: []
added: 2026-12-15
---

The plan: "It looks wrong".

What: one button, beside the line of `wall-says-what-and-why`, with a help for each thing the eye
sees. Why: a person knows "it slid off", not "drift". How: first run every check that needs no
camera (`wall-says-what-and-why`'s reasons, missing files, slow drawing, dead sound, a scan that
did not load) and, if one explains it, say that alone with its button. Otherwise show six small
drawings: *nothing there, slid off, too dark, blurred, a bright spot, frozen*. Each starts the
check that exists: position then put back; scan's focus; light level and daylight; glare; frame
pace and camera health. With the camera on, compare what it sees with what lumap drew (the camera
expectation) and start with the likeliest. End with one sentence, one button, and **That did not
help**, which offers the next. Files: new `panels/looks_wrong.rs`, `panels/scan/studio.rs` (its
checklist has the idea already), `state/readiness.rs`. Needs: `wall-says-what-and-why`;
`todo/camera-expectation-off-frame-loop` for the last part. Risk and fallback: a wrong guess, so
always show the other drawings. Done when: tests make each fault in turn (Master 0, missing film,
moved projector) and the first answer is right. Size: medium. Value 5. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-it-looks-wrong.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
