---
id: proof-sheet
title: The proof sheet: what was meant against what the camera saw, worst surface first
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/photo.rs, crates/lumap-app/src/editor/lab/check.rs, crates/lumap-app/src/editor/lab/glare.rs]
depends: []
added: 2026-12-15
---

The plan: The proof sheet.

What: one picture that answers "is it good?": for each scene what was meant, what the camera saw,
and a mark per surface (on its edge, too bright, too dim, cut off), worst first. Why the user
would notice: the assistant shows its work, and the owner sees in one look what to fix. It can be
kept as a memory of the evening. How: `POST /lab/proof {"cues": "all"}`, also a button *Show me
how it looks* in Perform. Steps through cues or surfaces, waits out the fade, takes a photo
through the existing photo taker, and turns the meant picture into camera pixels with the scan's
map. Marks come from code that is there: `outline_check` for edges, `glare_check` and `lint` for
light, the difference between the two pictures for "nothing arrived". The answer has the sheet,
the marks as JSON and for each a `fix` that is itself an action to send. Photos stay on the
computer unless the Co-Pilot's photo permission is on. Files: a new `lab/proof.rs`,
`lab/{photo,check,glare,lint}.rs`, `lumap-control/src/lab`. Needs: a scan. Without one: photos
only. Risk and fallback: a photo with a person in it: the sheet warns when presence sees someone
and waits up to 20 s for a clear view. Done when: a test with a fake camera puts one surface 12
pixels off and one at zero, and both are named first with the right `fix`. Size: medium. Value 5.
Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
