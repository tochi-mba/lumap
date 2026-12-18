---
id: tool-last-line-you-can-read
title: Set-up tool: Last Line You Can Read, the smallest words your room allows
status: open
priority: 3
area: library
files: [crates/lumap-session/src/scan/text_bands.rs, crates/lumap-vision/src/focus.rs, crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: each surface in turn.

Pitch: An eye chart for your projector: sit where you always sit and press down until you cannot
read it, and lumap never puts up smaller words than that again.

The moment: The bottom line, when somebody walks up to it, says "you cheated, go and sit down".

How it works: Lines of short random words, 72 px tall at the top and then 52, 38, 28, 20 and 14
px, in the same font as the clock and the notifications. You press down for each line read; the
last one is saved for that surface. Surfaces take turns, since one wall can be sharp and the box
beside it soft. Widgets and banners then know the smallest size that works there, and the Library
says "too small to read on the box from your seat" before you put something up. No camera: your
eyes are the instrument. With a scan it starts from what the scan already guesses, so two presses
are enough.

Settings: `Where I am` (name of the seat, default Sofa); `Words` (plain / silly, default silly).

Built from: `suggest_text_bands(scan, min_height_px, ..)` in
`crates/lumap-session/src/scan/text_bands.rs`, which needs exactly this number;
`crates/lumap-vision/src/focus.rs`; `best_text_hint` in
`crates/lumap-app/src/editor/panels/steps/content_features.rs`.

Hard part: The saved number has to be used, or it is only a game. Finish it with the three places
that read it: text bands, the Library's warning and widget sizes.

Done when: the number is saved per surface, undone in one step, and a test shows that a band
smaller than it is no longer suggested.

Size: small. Wow: 3.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-last-line-you-can-read.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
